// This file is part of the uutils coreutils package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

// spell-checker:ignore (encodings) lsbf msbf
// spell-checker:ignore unpadded
// spell-checker:ignore ABCDEFGHJKLMNPQRSTUVWXY Zabcdefghijkmnopqrstuvwxyz

use crate::error::{UResult, USimpleError};
use crate::translate;
use num_bigint::BigUint;
use std::collections::VecDeque;

pub use crate::features::codec::{
    BASE2LSBF, BASE2MSBF, BASE32, BASE32HEX, BASE64, BASE64URL,
    Encoding, HEXUPPER, HEXUPPER_PERMISSIVE,
};

/// Base64 packing on top of the shared table-driven codec.
pub struct Base64Wrapper {
    pub alphabet: &'static [u8],
    pub use_padding: bool,
    pub unpadded_multiple: usize,
    pub valid_decoding_multiple: usize,
}

impl Base64Wrapper {
    fn encoding(&self) -> &'static Encoding {
        // The URL-safe alphabet is the only one with '-' in it.
        if self.alphabet.contains(&b'-') {
            &BASE64URL
        } else {
            &BASE64
        }
    }

    fn decode_padded(
        &self,
        input: &[u8],
        output: &mut Vec<u8>,
    ) -> Result<(), ()> {
        self.encoding()
            .decode_append(input, output, true)
    }

    fn decode_unpadded(
        &self,
        input: &[u8],
        output: &mut Vec<u8>,
    ) -> Result<(), ()> {
        self.encoding()
            .decode_append(input, output, false)
    }

    pub fn new(
        use_padding: bool,
        valid_decoding_multiple: usize,
        unpadded_multiple: usize,
        alphabet: &'static [u8],
    ) -> Self {
        assert!(valid_decoding_multiple > 0);
        assert!(unpadded_multiple > 0);
        assert!(!alphabet.is_empty());

        Self {
            alphabet,
            use_padding,
            unpadded_multiple,
            valid_decoding_multiple,
        }
    }
}

impl SupportsFastDecodeAndEncode for Base64Wrapper {
    fn alphabet(&self) -> &'static [u8] {
        self.alphabet
    }

    fn decode_into_vec(
        &self,
        input: &[u8],
        output: &mut Vec<u8>,
    ) -> UResult<()> {
        let original_len = output.len();

        let decode_result = if self.use_padding {
            // GNU coreutils keeps decoding even when '=' appears before the true end
            // of the stream (e.g. concatenated padded chunks). Mirror that logic
            // by splitting at each '='-containing quantum, decoding those 4-byte
            // groups with the padded variant, then letting the remainder fall back
            // to whichever alphabet fits.
            let mut start = 0usize;
            while start < input.len() {
                let remaining = &input[start..];

                if remaining.is_empty() {
                    break;
                }

                if let Some(eq_rel_idx) = remaining
                    .iter()
                    .position(|&b| b == b'=')
                {
                    let blocks = (eq_rel_idx / 4) + 1;
                    let segment_len = blocks * 4;

                    if segment_len > remaining.len() {
                        return Err(USimpleError::new(
                            1,
                            translate!(
                                "encoding-error-invalid-input"
                            ),
                        ));
                    }

                    self.decode_padded(
                        &remaining[..segment_len],
                        output,
                    )
                        .map_err(|()| {
                            USimpleError::new(
                                1,
                                translate!(
                                "encoding-error-invalid-input"
                            ),
                            )
                        })?;

                    start += segment_len;
                } else {
                    // If there are no more '=' bytes the tail might still be padded
                    // (len % 4 == 0) or purposely unpadded (GNU --ignore-garbage or
                    // concatenated streams), so select the matching alphabet.
                    let decoded =
                        if remaining.len().is_multiple_of(4) {
                            self.decode_padded(remaining, output)
                        } else {
                            self.decode_unpadded(remaining, output)
                        };

                    decoded.map_err(|()| {
                        USimpleError::new(
                            1,
                            translate!(
                                "encoding-error-invalid-input"
                            ),
                        )
                    })?;

                    break;
                }
            }

            Ok(())
        } else {
            self.decode_unpadded(input, output)
                .map_err(|()| {
                    USimpleError::new(
                        1,
                        translate!("encoding-error-invalid-input"),
                    )
                })
        };

        if let Err(err) = decode_result {
            output.truncate(original_len);
            Err(err)
        } else {
            Ok(())
        }
    }

    fn encode_to_vec_deque(
        &self,
        input: &[u8],
        output: &mut VecDeque<u8>,
    ) -> UResult<()> {
        let encoded = self
            .encoding()
            .encode_to_vec(input, self.use_padding);

        output.extend(encoded);

        Ok(())
    }

    fn unpadded_multiple(&self) -> usize {
        self.unpadded_multiple
    }

    fn valid_decoding_multiple(&self) -> usize {
        self.valid_decoding_multiple
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Format {
    Base64,
    Base64Url,
    Base32,
    Base32Hex,
    Base16,
    Base2Lsbf,
    Base2Msbf,
    Z85,
    Base58,
}

pub struct Z85Wrapper {}

pub struct Base58Wrapper {}

pub struct EncodingWrapper {
    pub alphabet: &'static [u8],
    pub encoding: Encoding,
    pub unpadded_multiple: usize,
    pub valid_decoding_multiple: usize,
}

impl EncodingWrapper {
    pub fn new(
        encoding: Encoding,
        valid_decoding_multiple: usize,
        unpadded_multiple: usize,
        alphabet: &'static [u8],
    ) -> Self {
        assert!(valid_decoding_multiple > 0);

        assert!(unpadded_multiple > 0);

        assert!(!alphabet.is_empty());

        Self {
            alphabet,
            encoding,
            unpadded_multiple,
            valid_decoding_multiple,
        }
    }
}

pub struct PadResult {
    pub chunk: Vec<u8>,
    pub had_invalid_tail: bool,
}

pub trait SupportsFastDecodeAndEncode: Send + Sync {
    /// Returns the list of characters used by this encoding
    fn alphabet(&self) -> &'static [u8];

    fn decode_into_vec(
        &self,
        input: &[u8],
        output: &mut Vec<u8>,
    ) -> UResult<()>;

    fn encode_to_vec_deque(
        &self,
        input: &[u8],
        output: &mut VecDeque<u8>,
    ) -> UResult<()>;

    /// Inputs with a length that is a multiple of this number do not have padding when encoded. For instance:
    ///
    /// "The quick brown"
    ///
    /// is 15 characters (divisible by 3), so it is encoded in Base64 without padding:
    ///
    /// `"VGhlIHF1aWNrIGJyb3du"`
    ///
    /// While:
    ///
    /// "The quick brown fox"
    ///
    /// is 19 characters, which is not divisible by 3, so its Base64 representation has padding:
    ///
    /// `"VGhlIHF1aWNrIGJyb3duIGZveA=="`
    ///
    /// The encoding performed by `fast_encode` depends on this number being correct.
    fn unpadded_multiple(&self) -> usize;

    /// Data to decode must be a length that is multiple of this number
    ///
    /// The decoding performed by `fast_decode` depends on this number being correct.
    fn valid_decoding_multiple(&self) -> usize;

    /// Whether the decoder can flush partial chunks (multiples of `valid_decoding_multiple`)
    /// before seeing the full input. Defaults to `false` for encodings that must consume the
    /// entire input (e.g. base58).
    fn supports_partial_decode(&self) -> bool {
        false
    }

    /// Gives encoding-specific logic a chance to pad a trailing, non-empty remainder
    /// before the final decode attempt. The default implementation opts out.
    fn pad_remainder(
        &self,
        _remainder: &[u8],
    ) -> Option<PadResult> {
        None
    }
}

/// Turn big-endian base58 digit values into a number.
///
/// Converting digit by digit costs O(n²). Splitting the digits in two halves,
/// `high * 58^len(low) + low`, lets the big-number multiplication do the heavy
/// lifting, which is much faster on large inputs.
fn base58_digits_to_number(digits: &[u8]) -> BigUint {
    const SPLIT_THRESHOLD: usize = 256;
    if digits.len() <= SPLIT_THRESHOLD {
        // Every digit is below 58, so this cannot fail.
        return BigUint::from_radix_be(digits, 58)
            .unwrap_or_default();
    }
    let (high, low) = digits.split_at(digits.len() / 2);
    // A chunk long enough to overflow u32 could never fit in memory as a BigUint.
    let low_len = low.len() as u32;
    base58_digits_to_number(high) * BigUint::from(58u32).pow(low_len)
        + base58_digits_to_number(low)
}

/// The base58 alphabet.
const BASE58_ALPHABET: &[u8] =
    b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";

/// Symbol to digit lookup, built once at compile time.
const BASE58_VALUES: [u8; 256] =
    crate::features::codec::reverse_table(BASE58_ALPHABET);

impl SupportsFastDecodeAndEncode for Base58Wrapper {
    fn alphabet(&self) -> &'static [u8] {
        BASE58_ALPHABET
    }

    fn decode_into_vec(
        &self,
        input: &[u8],
        output: &mut Vec<u8>,
    ) -> UResult<()> {
        if input.is_empty() {
            return Ok(());
        }

        // Count leading zeros (will become leading 1s in base58)
        let leading_ones = input
            .iter()
            .take_while(|&&b| b == b'1')
            .count();

        // Skip leading 1s for conversion
        let input_trimmed = &input[leading_ones..];
        if input_trimmed.is_empty() {
            output.resize(output.len() + leading_ones, 0);
            return Ok(());
        }

        let digits = input_trimmed
            .iter()
            .map(|&byte| {
                let digit = BASE58_VALUES[usize::from(byte)];
                if digit == crate::features::codec::INVALID {
                    Err(USimpleError::new(
                        1,
                        translate!("encoding-error-invalid-input"),
                    ))
                } else {
                    Ok(digit)
                }
            })
            .collect::<UResult<Vec<u8>>>()?;

        output.resize(output.len() + leading_ones, 0);
        output.extend_from_slice(
            &base58_digits_to_number(&digits).to_bytes_be(),
        );
        Ok(())
    }

    fn encode_to_vec_deque(
        &self,
        input: &[u8],
        output: &mut VecDeque<u8>,
    ) -> UResult<()> {
        if input.is_empty() {
            return Ok(());
        }

        // Count leading zeros
        let leading_zeros = input
            .iter()
            .take_while(|&&b| b == 0)
            .count();

        // Skip leading zeros
        let input_trimmed = &input[leading_zeros..];
        if input_trimmed.is_empty() {
            for _ in 0..leading_zeros {
                output.push_back(b'1');
            }
            return Ok(());
        }

        let alphabet = self.alphabet();
        let digits =
            BigUint::from_bytes_be(input_trimmed).to_radix_be(58);

        // Add leading 1s for leading zeros in input
        for _ in 0..leading_zeros {
            output.push_back(b'1');
        }
        output.extend(
            digits
                .into_iter()
                .map(|digit| alphabet[usize::from(digit)]),
        );

        Ok(())
    }

    fn unpadded_multiple(&self) -> usize {
        // Base58 must encode the entire input as one big integer, not in chunks
        // Use a very large value to effectively disable chunking, but avoid overflow
        // when multiplied by ENCODE_IN_CHUNKS_OF_SIZE_MULTIPLE (1024) in base_common
        usize::MAX / 2048
    }

    fn valid_decoding_multiple(&self) -> usize {
        1 // Any length is valid for Base58
    }
}

/// The Z85 alphabet from the ZeroMQ specification.
const Z85_ALPHABET: &[u8] =
    b"0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ.-:+=^!/*?&<>()[]{}@%$#";

/// Symbol to digit lookup, built once at compile time.
const Z85_VALUES: [u8; 256] =
    crate::features::codec::reverse_table(Z85_ALPHABET);

impl Z85Wrapper {
    /// Decode one five-symbol group into four bytes.
    fn decode_group(input: &[u8]) -> Result<u32, ()> {
        let mut value = 0u64;
        for &byte in input {
            let digit = Z85_VALUES[usize::from(byte)];
            if digit == crate::features::codec::INVALID {
                return Err(());
            }
            value = value * 85 + u64::from(digit);
            if value > u64::from(u32::MAX) {
                return Err(());
            }
        }

        u32::try_from(value).map_err(|_| ())
    }

    /// Decode a padded tail group: the leading `#` symbols mark how many of
    /// the four bytes are missing, and the remaining value must fit.
    fn decode_tail(input: &[u8]) -> Result<Vec<u8>, ()> {
        let missing = input
            .iter()
            .take_while(|&&b| b == b'#')
            .count();
        if missing > 3 {
            return Err(());
        }

        let bytes =
            Self::decode_group(&input[missing..])?.to_be_bytes();
        let limit = 1u64 << (8 * (4 - missing));
        let value = u64::from(u32::from_be_bytes(bytes));
        if value >= limit {
            return Err(());
        }

        Ok(bytes[missing..].to_vec())
    }
}

impl SupportsFastDecodeAndEncode for Z85Wrapper {
    fn alphabet(&self) -> &'static [u8] {
        Z85_ALPHABET
    }

    fn decode_into_vec(
        &self,
        input: &[u8],
        output: &mut Vec<u8>,
    ) -> UResult<()> {
        if input.first() == Some(&b'#')
            || !input.len().is_multiple_of(5)
        {
            return Err(USimpleError::new(
                1,
                translate!("encoding-error-invalid-input"),
            ));
        }

        let has_tail =
            input.len() >= 5 && input[input.len() - 5] == b'#';
        let groups = if has_tail {
            &input[..input.len() - 5]
        } else {
            input
        };

        let mut decoded = Vec::with_capacity(input.len() / 5 * 4);
        for group in groups.as_chunks::<5>().0 {
            let value = Self::decode_group(group).map_err(|()| {
                USimpleError::new(
                    1,
                    translate!("encoding-error-invalid-input"),
                )
            })?;
            decoded.extend_from_slice(&value.to_be_bytes());
        }

        if has_tail {
            let tail = Self::decode_tail(&input[input.len() - 5..])
                .map_err(|()| {
                    USimpleError::new(
                        1,
                        translate!("encoding-error-invalid-input"),
                    )
                })?;
            decoded.extend(tail);
        }

        output.extend_from_slice(&decoded);

        Ok(())
    }

    fn valid_decoding_multiple(&self) -> usize {
        5
    }

    fn encode_to_vec_deque(
        &self,
        input: &[u8],
        output: &mut VecDeque<u8>,
    ) -> UResult<()> {
        // The Z85 specification only defines whole four-byte groups.
        if !input.len().is_multiple_of(4) {
            return Err(USimpleError::new(
                1,
                translate!(
                    "encoding-error-invalid-input-z85-length"
                ),
            ));
        }

        for group in input.as_chunks::<4>().0 {
            let mut value = u32::from_be_bytes(*group);
            let mut encoded = [0u8; 5];
            for slot in encoded.iter_mut().rev() {
                *slot = Z85_ALPHABET[(value % 85) as usize];
                value /= 85;
            }
            output.extend(encoded);
        }

        Ok(())
    }

    fn unpadded_multiple(&self) -> usize {
        4
    }
}

impl SupportsFastDecodeAndEncode for EncodingWrapper {
    fn alphabet(&self) -> &'static [u8] {
        self.alphabet
    }

    fn decode_into_vec(
        &self,
        input: &[u8],
        output: &mut Vec<u8>,
    ) -> UResult<()> {
        let output_len = output.len();

        let result = self.encoding.decode_append(
            input,
            output,
            self.encoding.has_padding(),
        );

        if result.is_err() {
            output.truncate(output_len);
        }

        result.map_err(|()| {
            USimpleError::new(
                1,
                translate!("encoding-error-invalid-input"),
            )
        })
    }

    fn valid_decoding_multiple(&self) -> usize {
        self.valid_decoding_multiple
    }

    fn encode_to_vec_deque(
        &self,
        input: &[u8],
        output: &mut VecDeque<u8>,
    ) -> UResult<()> {
        let mut encoded = Vec::with_capacity(
            self.encoding
                .encode_len(input.len(), true),
        );

        self.encoding.encode_append(
            input,
            &mut encoded,
            self.encoding.has_padding(),
        );

        output.extend(encoded);

        Ok(())
    }

    fn unpadded_multiple(&self) -> usize {
        self.unpadded_multiple
    }
}

pub struct Base32Wrapper {
    inner: EncodingWrapper,
}

impl Base32Wrapper {
    pub fn new(
        encoding: Encoding,
        valid_decoding_multiple: usize,
        unpadded_multiple: usize,
        alphabet: &'static [u8],
    ) -> Self {
        Self {
            inner: EncodingWrapper::new(
                encoding,
                valid_decoding_multiple,
                unpadded_multiple,
                alphabet,
            ),
        }
    }
}

impl SupportsFastDecodeAndEncode for Base32Wrapper {
    fn alphabet(&self) -> &'static [u8] {
        self.inner.alphabet()
    }

    fn decode_into_vec(
        &self,
        input: &[u8],
        output: &mut Vec<u8>,
    ) -> UResult<()> {
        self.inner
            .decode_into_vec(input, output)
    }

    fn encode_to_vec_deque(
        &self,
        input: &[u8],
        output: &mut VecDeque<u8>,
    ) -> UResult<()> {
        self.inner
            .encode_to_vec_deque(input, output)
    }

    fn unpadded_multiple(&self) -> usize {
        self.inner.unpadded_multiple()
    }

    fn valid_decoding_multiple(&self) -> usize {
        self.inner.valid_decoding_multiple()
    }

    fn pad_remainder(
        &self,
        remainder: &[u8],
    ) -> Option<PadResult> {
        const VALID_REMAINDERS: [usize; 4] = [2, 4, 5, 7];

        if remainder.is_empty() || remainder.contains(&b'=') {
            return None;
        }

        let mut len = remainder.len();
        let mut trimmed = false;

        while len > 0 && !VALID_REMAINDERS.contains(&len) {
            len -= 1;
            trimmed = true;
        }

        if len == 0 {
            return None;
        }

        let mut padded = remainder[..len].to_vec();
        let missing = self.valid_decoding_multiple() - padded.len();
        padded.extend(std::iter::repeat_n(b'=', missing));

        Some(PadResult {
            chunk: padded,
            had_invalid_tail: trimmed,
        })
    }

    fn supports_partial_decode(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::base58_digits_to_number;
    use num_bigint::BigUint;

    #[test]
    fn base58_split_conversion_matches_direct_conversion() {
        // Runs of zero digits make some halves start with zeros, which the
        // split must still weigh correctly.
        let digits: Vec<u8> = (0..3001u32)
            .map(|i| {
                if i % 700 < 300 {
                    0
                } else {
                    ((i * 29 + 5) % 58) as u8
                }
            })
            .collect();
        for len in [1, 256, 257, 1000, 3001] {
            let slice = &digits[digits.len() - len..];
            assert_eq!(
                base58_digits_to_number(slice),
                BigUint::from_radix_be(slice, 58).unwrap(),
                "length {len}"
            );
        }
    }
}
