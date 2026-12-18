// This file is part of the uutils coreutils package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

//! Table-driven base-N codec shared by `base32`, `base64`, `basenc` and
//! `cksum`.
//!
//! A base is described by its alphabet, the number of bits carried by one
//! symbol, the bit order and an optional padding character. Decoding uses a
//! 256-entry reverse table built at compile time, so turning an input byte
//! into its digit value is one indexed load instead of a search over the
//! alphabet.
//!
//! The bit packing is block based: a block is the smallest group of whole
//! input bytes that maps onto a whole number of symbols (three bytes to four
//! base64 symbols, five bytes to eight base32 symbols, and so on). Every
//! block is packed into a `u64` and then read out symbol by symbol, and the
//! process is reversed when decoding.

/// Value stored in the reverse table for a byte that is not a symbol.
pub const INVALID: u8 = u8::MAX;

/// Build the reverse table for `symbols`.
///
/// The value of a symbol is its position in the alphabet. A byte that is not
/// in the alphabet maps to [`INVALID`]. Duplicate symbols keep the first
/// value, so a permissive alphabet can add aliases without renumbering.
pub const fn reverse_table(symbols: &'static [u8]) -> [u8; 256] {
    let mut table = [INVALID; 256];
    let mut index = 0;
    while index < symbols.len() {
        let byte = symbols[index] as usize;
        if table[byte] == INVALID {
            table[byte] = index as u8;
        }
        index += 1;
    }

    table
}

/// One base-N encoding.
#[derive(Clone, Copy)]
pub struct Encoding {
    symbols: &'static [u8],
    values: [u8; 256],
    bits: usize,
    msb_first: bool,
    padding: Option<u8>,
}

impl Encoding {
    /// Build an encoding from its alphabet.
    ///
    /// `bits` is the number of bits per symbol, `msb_first` selects whether
    /// the bits of the input are consumed from the most significant end of
    /// each byte, and `padding` is the character used to fill a partial
    /// block, if the format pads.
    pub const fn new(
        symbols: &'static [u8],
        bits: usize,
        msb_first: bool,
        padding: Option<u8>,
    ) -> Self {
        Self {
            symbols,
            values: reverse_table(symbols),
            bits,
            msb_first,
            padding,
        }
    }

    /// Map `aliases` onto the consecutive values starting at `first`.
    ///
    /// This is how a permissive alphabet accepts lowercase hex digits
    /// without listing them twice in the encode alphabet.
    pub const fn with_aliases(
        mut self,
        aliases: &'static [u8],
        first: u8,
    ) -> Self {
        let mut index = 0;
        while index < aliases.len() {
            let byte = aliases[index] as usize;
            if self.values[byte] == INVALID {
                self.values[byte] = first + index as u8;
            }
            index += 1;
        }

        self
    }

    /// The alphabet used when encoding.
    pub const fn alphabet(&self) -> &'static [u8] {
        self.symbols
    }

    /// Whether this encoding pads a partial final block.
    pub const fn has_padding(&self) -> bool {
        self.padding.is_some()
    }

    /// Bytes of input that one whole block consumes.
    pub const fn block_bytes(&self) -> usize {
        match self.bits {
            1 | 2 | 4 => 1,
            3 | 6 => 3,
            5 => 5,
            _ => panic!("unsupported symbol width"),
        }
    }

    /// Symbols that one whole block produces.
    pub const fn block_symbols(&self) -> usize {
        self.block_bytes() * 8 / self.bits
    }

    /// Number of symbols `input_len` bytes occupy.
    pub const fn encode_len(
        &self,
        input_len: usize,
        pad: bool,
    ) -> usize {
        if pad && self.padding.is_some() {
            input_len.div_ceil(self.block_bytes())
                * self.block_symbols()
        } else {
            (8 * input_len).div_ceil(self.bits)
        }
    }

    const fn mask(&self) -> u64 {
        (1 << self.bits) - 1
    }

    /// Shift of the `index`th symbol inside a packed block.
    const fn symbol_shift(
        &self,
        index: usize,
    ) -> usize {
        if self.msb_first {
            self.bits * (self.block_symbols() - 1 - index)
        } else {
            self.bits * index
        }
    }

    /// Shift of the `index`th byte inside a packed block.
    const fn byte_shift(
        &self,
        index: usize,
    ) -> usize {
        let bytes = if self.msb_first {
            self.block_bytes() - 1 - index
        } else {
            index
        };

        8 * bytes
    }

    /// Pack up to one whole block into the big (or little) endian integer
    /// the symbol and byte positions refer to.
    #[inline]
    fn pack(
        &self,
        block: &[u8],
    ) -> u64 {
        let mut packed = 0u64;
        for (index, &byte) in block.iter().enumerate() {
            packed |= u64::from(byte) << self.byte_shift(index);
        }
        packed
    }

    /// Append the symbols for `input` to `output`.
    pub fn encode_append(
        &self,
        input: &[u8],
        output: &mut Vec<u8>,
        pad: bool,
    ) {
        let block_bytes = self.block_bytes();

        output.reserve(self.encode_len(input.len(), pad));

        let mut blocks = input.chunks_exact(block_bytes);
        for block in blocks.by_ref() {
            self.encode_block(block, output);
        }

        let tail = blocks.remainder();
        if tail.is_empty() {
            return;
        }

        self.encode_block_generic(tail, output);

        if let Some(padding) = self.padding
            && pad
        {
            let used = (8 * tail.len()).div_ceil(self.bits);
            output.resize(
                output.len() + self.block_symbols() - used,
                padding,
            );
        }
    }

    /// Encode one whole block with the shortest path the base allows.
    #[inline]
    fn encode_block(
        &self,
        block: &[u8],
        output: &mut Vec<u8>,
    ) {
        let symbols = self.symbols;

        if self.msb_first {
            match (self.bits, block.len()) {
                (6, 3) => {
                    let value = (u32::from(block[0]) << 16)
                        | (u32::from(block[1]) << 8)
                        | u32::from(block[2]);
                    output.extend_from_slice(&[
                        symbols[(value >> 18) as usize & 63],
                        symbols[(value >> 12) as usize & 63],
                        symbols[(value >> 6) as usize & 63],
                        symbols[value as usize & 63],
                    ]);
                    return;
                }
                (5, 5) => {
                    let value = (u64::from(block[0]) << 32)
                        | (u64::from(block[1]) << 24)
                        | (u64::from(block[2]) << 16)
                        | (u64::from(block[3]) << 8)
                        | u64::from(block[4]);
                    output.extend_from_slice(&[
                        symbols[(value >> 35) as usize & 31],
                        symbols[(value >> 30) as usize & 31],
                        symbols[(value >> 25) as usize & 31],
                        symbols[(value >> 20) as usize & 31],
                        symbols[(value >> 15) as usize & 31],
                        symbols[(value >> 10) as usize & 31],
                        symbols[(value >> 5) as usize & 31],
                        symbols[value as usize & 31],
                    ]);
                    return;
                }
                (4, 1) => {
                    output.extend_from_slice(&[
                        symbols[usize::from(block[0] >> 4)],
                        symbols[usize::from(block[0] & 15)],
                    ]);
                    return;
                }
                (1, 1) => {
                    for shift in (0..8).rev() {
                        output.push(
                            symbols
                                [usize::from(block[0] >> shift & 1)],
                        );
                    }
                    return;
                }
                _ => {}
            }
        } else if self.bits == 1 && block.len() == 1 {
            for shift in 0..8 {
                output.push(
                    symbols[usize::from(block[0] >> shift & 1)],
                );
            }
            return;
        }

        self.encode_block_generic(block, output);
    }

    /// Shift-and-mask encoder used for partial blocks and unusual bases.
    fn encode_block_generic(
        &self,
        block: &[u8],
        output: &mut Vec<u8>,
    ) {
        let block_symbols = self.block_symbols();
        let bits = self.bits;
        let mask = self.mask();
        let symbols = self.symbols;
        let packed = self.pack(block);
        let used = (8 * block.len()).div_ceil(bits);

        if self.msb_first {
            let mut remaining = block_symbols;
            for _ in 0..used {
                remaining -= 1;
                let value =
                    ((packed >> (bits * remaining)) & mask) as usize;
                output.push(symbols[value]);
            }
        } else {
            for index in 0..used {
                let value =
                    ((packed >> (bits * index)) & mask) as usize;
                output.push(symbols[value]);
            }
        }
    }

    /// Encode `input` into a fresh buffer.
    pub fn encode_to_vec(
        &self,
        input: &[u8],
        pad: bool,
    ) -> Vec<u8> {
        let mut output = Vec::new();
        self.encode_append(input, &mut output, pad);
        output
    }

    /// Decode `input`, appending the bytes to `output`.
    ///
    /// With `padded` set, the input must be a whole number of blocks and a
    /// block may only end in padding characters. Without it, a final partial
    /// block is accepted as long as the bits it leaves over are zero.
    // The only failure mode is invalid input; callers turn it straight into
    // the utilities' "invalid input" message, so there is nothing to carry.
    #[allow(clippy::result_unit_err)]
    pub fn decode_append(
        &self,
        input: &[u8],
        output: &mut Vec<u8>,
        padded: bool,
    ) -> Result<(), ()> {
        self.decode_impl(input, output, padded, true)
    }

    /// Decode base64 the way the WHATWG forgiving-base64 algorithm does.
    ///
    /// ASCII whitespace is dropped, one or two trailing `=` characters are
    /// optional, and the bits a partial final block leaves over are ignored
    /// instead of having to be zero.
    #[allow(clippy::result_unit_err)]
    pub fn decode_forgiving(
        &self,
        input: &[u8],
        output: &mut Vec<u8>,
    ) -> Result<(), ()> {
        let cleaned: Vec<u8> = input
            .iter()
            .copied()
            .filter(|byte| !byte.is_ascii_whitespace())
            .collect();

        let mut data = &cleaned[..];
        if data.len().is_multiple_of(4) {
            for _ in 0..2 {
                if data.last() == Some(&b'=') {
                    data = &data[..data.len() - 1];
                }
            }
        }

        if data.len() % 4 == 1 {
            return Err(());
        }

        self.decode_impl(data, output, false, false)
    }

    fn decode_impl(
        &self,
        input: &[u8],
        output: &mut Vec<u8>,
        padded: bool,
        check_trailing: bool,
    ) -> Result<(), ()> {
        let block_symbols = self.block_symbols();

        output.reserve(input.len() * self.bits / 8 + 1);

        if padded && self.padding.is_some() {
            if !input
                .len()
                .is_multiple_of(block_symbols)
            {
                return Err(());
            }

            let padding = self.padding.unwrap_or_default();

            // Every complete block leaves no trailing bits behind and cannot
            // contain padding, since padding only closes the very last block.
            // Decoding them first keeps the per-block padding scan and the
            // trailing-bit check off the hot path.
            let mut blocks = input.chunks_exact(block_symbols);
            let last = blocks.next_back();

            for block in blocks {
                self.decode_block(block, output)?;
            }

            if let Some(block) = last {
                let used = block.len()
                    - block
                    .iter()
                    .rev()
                    .take_while(|&&byte| byte == padding)
                    .count();

                if used == 0 || self.bits * used % 8 >= self.bits {
                    return Err(());
                }

                let symbols = &block[..used];
                self.decode_block(symbols, output)?;
                if check_trailing {
                    self.check_trailing_bits(symbols)?;
                }
            }

            return Ok(());
        }

        let trailing = self.bits * input.len() % 8;
        let used = input.len() - trailing / self.bits;

        for block in input[..used].chunks(block_symbols) {
            self.decode_block(block, output)?;
        }

        if check_trailing {
            self.check_trailing_bits(input)?;
        }

        Ok(())
    }

    /// Decode one block of at most `block_symbols` symbols.
    #[inline]
    fn decode_block(
        &self,
        symbols: &[u8],
        output: &mut Vec<u8>,
    ) -> Result<(), ()> {
        let values = &self.values;

        if self.msb_first {
            match (self.bits, symbols.len()) {
                (6, 4) => {
                    let mut value = 0u32;
                    for &byte in symbols {
                        let digit = values[usize::from(byte)];
                        if digit >= 64 {
                            return Err(());
                        }
                        value = (value << 6) | u32::from(digit);
                    }
                    output.extend_from_slice(&[
                        (value >> 16) as u8,
                        (value >> 8) as u8,
                        value as u8,
                    ]);
                    return Ok(());
                }
                (5, 8) => {
                    let mut value = 0u64;
                    for &byte in symbols {
                        let digit = values[usize::from(byte)];
                        if digit >= 32 {
                            return Err(());
                        }
                        value = (value << 5) | u64::from(digit);
                    }
                    output.extend_from_slice(&[
                        (value >> 32) as u8,
                        (value >> 24) as u8,
                        (value >> 16) as u8,
                        (value >> 8) as u8,
                        value as u8,
                    ]);
                    return Ok(());
                }
                (4, 2) => {
                    let high = values[usize::from(symbols[0])];
                    let low = values[usize::from(symbols[1])];
                    if high >= 16 || low >= 16 {
                        return Err(());
                    }
                    output.push((high << 4) | low);
                    return Ok(());
                }
                (1, 8) => {
                    let mut value = 0u8;
                    for &byte in symbols {
                        let digit = values[usize::from(byte)];
                        if digit >= 2 {
                            return Err(());
                        }
                        value = (value << 1) | digit;
                    }
                    output.push(value);
                    return Ok(());
                }
                _ => {}
            }
        } else if self.bits == 1 && symbols.len() == 8 {
            let mut value = 0u8;
            for (index, &byte) in symbols.iter().enumerate() {
                let digit = values[usize::from(byte)];
                if digit >= 2 {
                    return Err(());
                }
                value |= digit << index;
            }
            output.push(value);
            return Ok(());
        }

        let limit = 1u8 << self.bits;

        let mut packed = 0u64;
        for (index, &byte) in symbols.iter().enumerate() {
            let value = self.values[usize::from(byte)];
            if value >= limit {
                return Err(());
            }

            packed |= u64::from(value) << self.symbol_shift(index);
        }

        for index in 0..(self.bits * symbols.len() / 8) {
            let byte = (packed >> self.byte_shift(index)) as u8;
            output.push(byte);
        }

        // The symbol positions above are relative to a whole block even when
        // a tail is short, which is what leaves the unused bits at the end.
        debug_assert!(symbols.len() <= self.block_symbols());

        Ok(())
    }

    /// Reject a tail whose unused low bits are not zero.
    fn check_trailing_bits(
        &self,
        input: &[u8],
    ) -> Result<(), ()> {
        if 8 % self.bits == 0 {
            return Ok(());
        }

        let trailing = self.bits * input.len() % 8;
        if trailing == 0 {
            return Ok(());
        }

        let mut mask = (1 << trailing) - 1;
        if !self.msb_first {
            mask <<= self.bits - trailing;
        }

        let last = input.last().ok_or(())?;
        let value = self.values[usize::from(*last)];
        if value == INVALID || u64::from(value) & mask != 0 {
            return Err(());
        }

        Ok(())
    }
}

/// Upper- and lowercase hexadecimal digits, encoding with the uppercase ones.
pub const HEXUPPER: Encoding =
    Encoding::new(b"0123456789ABCDEF", 4, true, None);

/// Hexadecimal that also accepts lowercase digits while decoding.
pub const HEXUPPER_PERMISSIVE: Encoding =
    HEXUPPER.with_aliases(b"abcdef", 10);

/// Binary, most significant bit of each byte first.
pub const BASE2MSBF: Encoding = Encoding::new(b"01", 1, true, None);

/// Binary, least significant bit of each byte first.
pub const BASE2LSBF: Encoding = Encoding::new(b"01", 1, false, None);

/// RFC 4648 base32.
pub const BASE32: Encoding = Encoding::new(
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567",
    5,
    true,
    Some(b'='),
);

/// RFC 4648 base32 extended hexadecimal alphabet.
pub const BASE32HEX: Encoding = Encoding::new(
    b"0123456789ABCDEFGHIJKLMNOPQRSTUV",
    5,
    true,
    Some(b'='),
);

/// RFC 4648 base64.
pub const BASE64: Encoding = Encoding::new(
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/",
    6,
    true,
    Some(b'='),
);

/// RFC 4648 base64 with the URL-safe alphabet.
pub const BASE64URL: Encoding = Encoding::new(
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_",
    6,
    true,
    Some(b'='),
);

/// ASCII-only assertion for the unsafe string conversion below.
const fn assert_ascii(symbols: &[u8]) {
    let mut index = 0;
    while index < symbols.len() {
        assert!(symbols[index].is_ascii());
        index += 1;
    }
}

impl Encoding {
    /// Encode `input` into a `String` without a UTF-8 check.
    ///
    /// Every symbol is asserted to be ASCII when the encoding is built, so
    /// the bytes are always valid UTF-8.
    pub fn encode_to_string(
        &self,
        input: &[u8],
        pad: bool,
    ) -> String {
        assert_ascii(self.symbols);
        // SAFETY: `symbols` only contains ASCII bytes, which are valid UTF-8.
        unsafe {
            String::from_utf8_unchecked(
                self.encode_to_vec(input, pad),
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round_trip(
        encoding: &Encoding,
        input: &[u8],
        padded: bool,
    ) {
        let encoded = encoding.encode_to_vec(input, padded);
        let mut decoded = Vec::new();
        encoding
            .decode_append(&encoded, &mut decoded, padded)
            .unwrap_or_else(|()| {
                panic!("decode failed for {encoded:?}")
            });
        assert_eq!(decoded, input);
    }

    #[test]
    fn base64_vectors() {
        let cases: &[(&[u8], &[u8])] = &[
            (b"", b""),
            (b"f", b"Zg=="),
            (b"fo", b"Zm8="),
            (b"foo", b"Zm9v"),
            (b"foob", b"Zm9vYg=="),
            (b"fooba", b"Zm9vYmE="),
            (b"foobar", b"Zm9vYmFy"),
            (b"Hello, World!", b"SGVsbG8sIFdvcmxkIQ=="),
        ];

        for &(input, expected) in cases {
            assert_eq!(BASE64.encode_to_vec(input, true), expected);
            round_trip(&BASE64, input, true);
        }
    }

    #[test]
    fn base64_url_vectors() {
        assert_eq!(
            BASE64URL.encode_to_vec(&[0xfb, 0xff], true),
            b"-_8="
        );
        round_trip(&BASE64URL, &[0xfb, 0xff, 0x00, 0x7f], true);
    }

    #[test]
    fn base32_vectors() {
        let cases: &[(&[u8], &[u8])] = &[
            (b"", b""),
            (b"f", b"MY======"),
            (b"fo", b"MZXQ===="),
            (b"foo", b"MZXW6==="),
            (b"foob", b"MZXW6YQ="),
            (b"fooba", b"MZXW6YTB"),
            (b"foobar", b"MZXW6YTBOI======"),
        ];

        for &(input, expected) in cases {
            assert_eq!(BASE32.encode_to_vec(input, true), expected);
            round_trip(&BASE32, input, true);
        }
    }

    #[test]
    fn base32hex_vectors() {
        assert_eq!(
            BASE32HEX.encode_to_vec(b"foobar", true),
            b"CPNMUOJ1E8======"
        );
        round_trip(&BASE32HEX, b"foobar", true);
    }

    #[test]
    fn hex_vectors() {
        assert_eq!(
            HEXUPPER.encode_to_vec(&[0x00, 0x01, 0xfe, 0xff], false),
            b"0001FEFF"
        );

        let mut decoded = Vec::new();
        HEXUPPER_PERMISSIVE
            .decode_append(b"0001feFF", &mut decoded, false)
            .expect("lowercase hex decodes");
        assert_eq!(decoded, [0x00, 0x01, 0xfe, 0xff]);
    }

    #[test]
    fn base2_vectors() {
        let input = b"lsbf";
        assert_eq!(
            BASE2MSBF.encode_to_vec(input, false),
            b"01101100011100110110001001100110"
        );
        assert_eq!(
            BASE2LSBF.encode_to_vec(input, false),
            b"00110110110011100100011001100110"
        );

        round_trip(&BASE2MSBF, input, false);
        round_trip(&BASE2LSBF, input, false);
    }

    #[test]
    fn decoding_accepts_unpadded_tails() {
        let mut decoded = Vec::new();
        BASE64
            .decode_append(b"Zg", &mut decoded, false)
            .unwrap();
        assert_eq!(decoded, b"f");

        let mut decoded = Vec::new();
        BASE64
            .decode_append(b"Zm8", &mut decoded, false)
            .unwrap();
        assert_eq!(decoded, b"fo");
    }

    #[test]
    fn decoding_rejects_non_zero_trailing_bits() {
        let mut decoded = Vec::new();
        assert!(
            BASE64
                .decode_append(b"Zh", &mut decoded, false)
                .is_err()
        );
    }

    #[test]
    fn decoding_rejects_bad_padding() {
        for input in
            [&b"Zg="[..], &b"Zg==="[..], &b"===="[..], &b"Z==="[..]]
        {
            let mut decoded = Vec::new();
            assert!(
                BASE64
                    .decode_append(input, &mut decoded, true)
                    .is_err(),
                "{input:?} must not decode"
            );
        }
    }

    #[test]
    fn decoding_rejects_a_bad_symbol() {
        let mut decoded = Vec::new();
        assert!(
            BASE64
                .decode_append(b"Zm9v*", &mut decoded, false)
                .is_err()
        );
    }
}
