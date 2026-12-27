// This file is part of the uutils coreutils package.
//
// For the full copyright and license information, please view the LICENSE
// file that was distributed with this source code.

//! Integer factorization for the `factor` utility.
//!
//! The implementation is self-contained and builds on `num-bigint` 0.5:
//! deterministic Miller-Rabin for `u64`, Miller-Rabin over `BigUint` for
//! larger values, perfect-power detection, and Pollard's rho. Values wider
//! than `u64` use Montgomery arithmetic in Pollard's rho so that each step
//! avoids a division; that part follows the design of `num-prime`'s
//! `montgomery` module (MIT/Apache-2.0), itself modelled on KACTL's
//! `Factor.h` (CC0-1.0).

use std::cmp::Ordering;
use std::collections::BTreeMap;

use num_bigint::BigUint;
use num_integer::{Integer, Roots};
use num_traits::{One, ToPrimitive, Zero};

/// Primes used for quick trial division before any advanced method.
const SMALL_PRIMES: [u64; 54] = [
    2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47, 53, 59,
    61, 67, 71, 73, 79, 83, 89, 97, 101, 103, 107, 109, 113, 127,
    131, 137, 139, 149, 151, 157, 163, 167, 173, 179, 181, 191, 193,
    197, 199, 211, 223, 227, 229, 233, 239, 241, 251,
];

/// Witnesses that make Miller-Rabin deterministic for all `u64` values.
const WITNESS64: [u64; 7] =
    [2, 325, 9375, 28178, 450775, 9780504, 1795265022];

/// Prime bases for Miller-Rabin on values wider than `u64`.
const MR_BASES: [u64; 32] = [
    2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47, 53, 59,
    61, 67, 71, 73, 79, 83, 89, 97, 101, 103, 107, 109, 113, 127,
    131,
];

fn mul_mod_u64(
    a: u64,
    b: u64,
    modulus: u64,
) -> u64 {
    ((u128::from(a) * u128::from(b)) % u128::from(modulus)) as u64
}

fn mod_pow_u64(
    mut base: u64,
    mut exponent: u64,
    modulus: u64,
) -> u64 {
    let mut result = 1u64 % modulus;
    base %= modulus;
    while exponent != 0 {
        if exponent & 1 == 1 {
            result = mul_mod_u64(result, base, modulus);
        }
        exponent >>= 1;
        if exponent != 0 {
            base = mul_mod_u64(base, base, modulus);
        }
    }
    result
}

fn gcd_u64(
    mut a: u64,
    mut b: u64,
) -> u64 {
    while b != 0 {
        let remainder = a % b;
        a = b;
        b = remainder;
    }
    a
}

/// Deterministic Miller-Rabin primality test for `u64`.
fn is_prime_u64(n: u64) -> bool {
    if n < 2 {
        return false;
    }
    for p in [2u64, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37] {
        if n.is_multiple_of(p) {
            return n == p;
        }
    }

    let n_minus_1 = n - 1;
    let shift = n_minus_1.trailing_zeros();
    let odd = n_minus_1 >> shift;

    for witness in WITNESS64 {
        let base = witness % n;
        if base == 0 {
            continue;
        }
        let mut x = mod_pow_u64(base, odd, n);
        if x == 1 || x == n_minus_1 {
            continue;
        }
        let mut passed = false;
        for _ in 1..shift {
            x = mul_mod_u64(x, x, n);
            if x == n_minus_1 {
                passed = true;
                break;
            }
        }
        if !passed {
            return false;
        }
    }
    true
}

fn is_small_prime(value: u32) -> bool {
    if value < 2 {
        return false;
    }
    let mut divisor = 2u32;
    while divisor * divisor <= value {
        if value.is_multiple_of(divisor) {
            return false;
        }
        divisor += 1;
    }
    true
}

/// Splits a deterministic pseudo-random stream seeded from the number
/// being factored.
struct SplitMix64(u64);

impl SplitMix64 {
    fn next_u64(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
}

/// Pollard's rho with Brent's cycle detection, for `u64`.
fn brent_rho_u64(
    modulus: u64,
    constant: u64,
    seed: u64,
) -> Option<u64> {
    let step = |value: u64| -> u64 {
        let squared = u128::from(value) * u128::from(value)
            + u128::from(constant);
        (squared % u128::from(modulus)) as u64
    };

    const BATCH: u64 = 128;

    let mut hare = seed;
    let mut gcd = 1u64;
    let mut cycle_len = 1u64;
    let mut product = 1u64;
    let mut tortoise = 0u64;
    let mut saved = 0u64;

    while gcd == 1 {
        tortoise = hare;
        for _ in 0..cycle_len {
            hare = step(hare);
        }
        let mut processed = 0u64;
        while processed < cycle_len && gcd == 1 {
            saved = hare;
            let limit = BATCH.min(cycle_len - processed);
            for _ in 0..limit {
                hare = step(hare);
                let difference = tortoise.abs_diff(hare);
                product = mul_mod_u64(product, difference, modulus);
            }
            gcd = gcd_u64(product, modulus);
            processed += limit;
        }
        cycle_len = cycle_len.saturating_mul(2);
    }

    if gcd == modulus {
        loop {
            saved = step(saved);
            let difference = tortoise.abs_diff(saved);
            gcd = gcd_u64(difference, modulus);
            if gcd > 1 {
                break;
            }
        }
    }

    if gcd > 1 && gcd < modulus {
        Some(gcd)
    } else {
        None
    }
}

fn pollard_rho_u64(n: u64) -> u64 {
    let mut rng = SplitMix64(n);
    loop {
        let c = rng.next_u64() % (n - 1) + 1;
        let x0 = rng.next_u64() % (n - 2) + 2;
        if let Some(divisor) = brent_rho_u64(n, c, x0) {
            return divisor;
        }
    }
}

fn perfect_power_u64(x: u64) -> Option<(u64, u32)> {
    let max_exp = 64 - x.leading_zeros();
    for exponent in 2..=max_exp {
        if !is_small_prime(exponent) {
            continue;
        }
        let root = x.nth_root(exponent);
        if root <= 1 {
            break;
        }
        if root.pow(exponent) == x {
            return Some((root, exponent));
        }
    }
    None
}

/// Factorizes `n` with the fast `u64` path.
pub fn factorize_u64(mut n: u64) -> BTreeMap<u64, usize> {
    let mut result = BTreeMap::new();
    if n <= 1 {
        return result;
    }

    let twos = n.trailing_zeros();
    if twos != 0 {
        result.insert(2, twos as usize);
        n >>= twos;
    }

    let mut residual_is_prime = false;
    for &prime in SMALL_PRIMES.iter().skip(1) {
        if prime * prime > n {
            residual_is_prime = true;
            break;
        }
        if n.is_multiple_of(prime) {
            let mut exponent = 0usize;
            while n.is_multiple_of(prime) {
                n /= prime;
                exponent += 1;
            }
            result.insert(prime, exponent);
        }
    }

    if n == 1 {
        return result;
    }
    if residual_is_prime || is_prime_u64(n) {
        *result.entry(n).or_insert(0) += 1;
        return result;
    }

    let mut todo = vec![(n, 1usize)];
    while let Some((value, multiplier)) = todo.pop() {
        if value == 1 {
            continue;
        }
        if is_prime_u64(value) {
            *result.entry(value).or_insert(0) += multiplier;
            continue;
        }
        if let Some((root, exponent)) = perfect_power_u64(value) {
            todo.push((root, multiplier * exponent as usize));
            continue;
        }
        let divisor = pollard_rho_u64(value);
        todo.push((divisor, multiplier));
        todo.push((value / divisor, multiplier));
    }

    result
}

/// Montgomery arithmetic modulo an odd `n`, held as little-endian
/// 64-bit limbs. Values are residues in `[0, n)`; `mulredc` computes
/// `lhs * rhs * R^-1 mod n` for `R = 2^(64 * limbs)`.
struct Montgomery {
    n: Vec<u64>,
    /// `-n^-1 mod 2^64`
    n0inv: u64,
}

/// `x^-1 mod 2^64`, for odd `x`, by Newton's iteration.
fn inverse_mod_2_64(x: u64) -> u64 {
    let mut y = x;
    for _ in 0..5 {
        y = y.wrapping_mul(2u64.wrapping_sub(x.wrapping_mul(y)));
    }
    y
}

fn to_limbs(
    x: &BigUint,
    len: usize,
) -> Vec<u64> {
    let mut limbs: Vec<u64> = x.iter_u64_digits().collect();
    limbs.resize(len, 0);
    limbs
}

fn from_limbs(limbs: &[u64]) -> BigUint {
    let mut bytes = Vec::with_capacity(limbs.len() * 8);
    for limb in limbs {
        bytes.extend_from_slice(&limb.to_le_bytes());
    }
    BigUint::from_bytes_le(&bytes)
}

impl Montgomery {
    /// `n` must be odd and larger than one.
    fn new(n: &BigUint) -> Self {
        let limbs: Vec<u64> = n.iter_u64_digits().collect();
        let n0inv = inverse_mod_2_64(limbs[0]).wrapping_neg();
        Self { n: limbs, n0inv }
    }

    fn len(&self) -> usize {
        self.n.len()
    }

    /// Whether `x`, extended with `high` as its most significant limb, is
    /// `>= n`.
    fn geq(
        &self,
        x: &[u64],
        high: u64,
    ) -> bool {
        if high != 0 {
            return true;
        }
        for (a, b) in x.iter().zip(&self.n).rev() {
            match a.cmp(b) {
                Ordering::Equal => {}
                other => return other == Ordering::Greater,
            }
        }
        true
    }

    /// `x -= n`, dropping the borrow out of the most significant limb.
    fn sub_n(
        &self,
        x: &mut [u64],
    ) {
        let mut borrow = 0u64;
        for (a, b) in x.iter_mut().zip(&self.n) {
            let (difference, borrow1) = a.overflowing_sub(*b);
            let (difference, borrow2) =
                difference.overflowing_sub(borrow);
            *a = difference;
            borrow = u64::from(borrow1 | borrow2);
        }
    }

    /// `out = lhs * rhs * R^-1 mod n`, by the CIOS variant of Montgomery
    /// multiplication. `acc` is scratch space of `n.len() + 2` limbs.
    #[allow(clippy::cast_possible_truncation)]
    fn mulredc(
        &self,
        lhs: &[u64],
        rhs: &[u64],
        out: &mut [u64],
        acc: &mut [u64],
    ) {
        let len = self.len();
        for limb in acc.iter_mut() {
            *limb = 0;
        }

        for &rhs_i in &rhs[..len] {
            let rhs_i = u128::from(rhs_i);
            let mut carry = 0u128;
            for j in 0..len {
                let current = u128::from(acc[j])
                    + u128::from(lhs[j]) * rhs_i
                    + carry;
                acc[j] = current as u64;
                carry = current >> 64;
            }
            let current = u128::from(acc[len]) + carry;
            acc[len] = current as u64;
            acc[len + 1] = (current >> 64) as u64;

            let quotient =
                u128::from(acc[0].wrapping_mul(self.n0inv));
            let mut carry = (u128::from(acc[0])
                + quotient * u128::from(self.n[0]))
                >> 64;
            for j in 1..len {
                let current = u128::from(acc[j])
                    + quotient * u128::from(self.n[j])
                    + carry;
                acc[j - 1] = current as u64;
                carry = current >> 64;
            }
            let current = u128::from(acc[len]) + carry;
            acc[len - 1] = current as u64;
            acc[len] = acc[len + 1] + (current >> 64) as u64;
        }

        out.copy_from_slice(&acc[..len]);
        if self.geq(out, acc[len]) {
            self.sub_n(out);
        }
    }

    /// `x = x + c mod n`, for `c` smaller than `n`.
    #[allow(clippy::cast_possible_truncation)]
    fn addc(
        &self,
        x: &mut [u64],
        c: u64,
    ) {
        let mut carry = u128::from(c);
        for limb in x.iter_mut() {
            let current = u128::from(*limb) + carry;
            *limb = current as u64;
            carry = current >> 64;
        }
        if self.geq(x, carry as u64) {
            self.sub_n(x);
        }
    }

    /// `out = lhs + rhs mod n`.
    #[allow(clippy::cast_possible_truncation)]
    fn add(
        &self,
        lhs: &[u64],
        rhs: &[u64],
        out: &mut [u64],
    ) {
        let mut carry = 0u128;
        for (index, out_limb) in out.iter_mut().enumerate() {
            let current = u128::from(lhs[index])
                + u128::from(rhs[index])
                + carry;
            *out_limb = current as u64;
            carry = current >> 64;
        }
        if self.geq(out, carry as u64) {
            self.sub_n(out);
        }
    }

    /// `out = lhs - rhs mod n`.
    #[allow(clippy::cast_possible_truncation)]
    fn sub(
        &self,
        lhs: &[u64],
        rhs: &[u64],
        out: &mut [u64],
    ) {
        let mut borrow = 0u64;
        for (index, out_limb) in out.iter_mut().enumerate() {
            let (difference, borrow1) =
                lhs[index].overflowing_sub(rhs[index]);
            let (difference, borrow2) =
                difference.overflowing_sub(borrow);
            *out_limb = difference;
            borrow = u64::from(borrow1 | borrow2);
        }
        if borrow != 0 {
            let mut carry = 0u128;
            for (out_limb, n_limb) in out.iter_mut().zip(&self.n) {
                let current = u128::from(*out_limb)
                    + u128::from(*n_limb)
                    + carry;
                *out_limb = current as u64;
                carry = current >> 64;
            }
        }
    }
}

/// Finds a non-trivial divisor of the odd composite `n` with Pollard's
/// rho over Montgomery arithmetic. `n` must be composite and not a
/// perfect power.
fn pollard_rho_big(n: &BigUint) -> BigUint {
    /// Differences accumulated into `prod` per gcd.
    const BATCH: usize = 128;

    let mont = Montgomery::new(n);
    let len = mont.len();
    let mut scratch = vec![0u64; len + 2];
    // 1 in Montgomery form, i.e. R mod n.
    let one = to_limbs(&((BigUint::one() << (64 * len)) % n), len);

    let mut diff = vec![0u64; len];
    let mut next = vec![0u64; len];

    // Both walkers start at 2 in Montgomery form; prod accumulates the
    // differences whose gcd with n is taken once per batch.
    let mut tortoise = vec![0u64; len];
    mont.add(&one, &one, &mut tortoise);
    let start = tortoise.clone();
    let mut hare = tortoise.clone();
    let mut prod = one;

    let mut c = 1u64;
    let mut steps = 0usize;
    loop {
        if tortoise == hare {
            c += 1;
            tortoise.copy_from_slice(&start);
            hare.copy_from_slice(&start);
        }

        mont.sub(&tortoise, &hare, &mut diff);
        mont.mulredc(&prod, &diff, &mut next, &mut scratch);
        if next.iter().any(|&limb| limb != 0) {
            prod.copy_from_slice(&next);
        }

        // The tortoise takes one step, the hare two.
        mont.mulredc(&tortoise, &tortoise, &mut next, &mut scratch);
        std::mem::swap(&mut tortoise, &mut next);
        mont.addc(&mut tortoise, c);
        for _ in 0..2 {
            mont.mulredc(&hare, &hare, &mut next, &mut scratch);
            std::mem::swap(&mut hare, &mut next);
            mont.addc(&mut hare, c);
        }

        steps += 1;
        if steps == BATCH {
            steps = 0;
            let gcd = from_limbs(&prod).gcd(n);
            if !gcd.is_one() {
                return gcd;
            }
        }
    }
}

/// Miller-Rabin primality test using `BigUint` modular exponentiation.
fn is_prime_biguint(n: &BigUint) -> bool {
    if let Some(small) = n.to_u64() {
        return is_prime_u64(small);
    }
    if n.is_even() {
        return false;
    }
    for &prime in &SMALL_PRIMES {
        if (n % (prime as u32)).is_zero() {
            return false;
        }
    }

    let one = BigUint::one();
    let n_minus_1 = n - &one;
    let shift = n_minus_1.trailing_zeros().unwrap_or(0) as usize;
    let odd = &n_minus_1 >> shift;

    for &base in &MR_BASES {
        let a = BigUint::from(base);
        if a >= *n {
            continue;
        }
        let mut x = a.modpow(&odd, n);
        if x == one || x == n_minus_1 {
            continue;
        }
        let mut passed = false;
        for _ in 1..shift {
            x = (&x * &x) % n;
            if x == n_minus_1 {
                passed = true;
                break;
            }
            if x == one {
                return false;
            }
        }
        if !passed {
            return false;
        }
    }
    true
}

/// If `x` is a perfect power, returns its root and prime exponent.
fn perfect_power(x: &BigUint) -> Option<(BigUint, u32)> {
    let max_exp = u32::try_from(x.bits()).unwrap_or(u32::MAX);
    for exponent in 2..=max_exp {
        if !is_small_prime(exponent) {
            continue;
        }
        let root = x.nth_root(exponent);
        if root.is_one() {
            break;
        }
        if root.pow(exponent) == *x {
            return Some((root, exponent));
        }
    }
    None
}

/// Factors the odd residual that has already passed trial division.
fn factor_big_after_small(
    residual: BigUint
) -> BTreeMap<BigUint, usize> {
    let mut result = BTreeMap::new();
    let mut todo = vec![(residual, 1usize)];

    while let Some((value, multiplier)) = todo.pop() {
        if value <= BigUint::one() {
            continue;
        }
        if let Some(small) = value.to_u64() {
            for (prime, exponent) in factorize_u64(small) {
                *result
                    .entry(BigUint::from(prime))
                    .or_insert(0) += exponent * multiplier;
            }
            continue;
        }
        if is_prime_biguint(&value) {
            *result.entry(value).or_insert(0) += multiplier;
            continue;
        }
        if let Some((root, exponent)) = perfect_power(&value) {
            todo.push((root, multiplier * exponent as usize));
            continue;
        }
        let divisor = pollard_rho_big(&value);
        let quotient = &value / &divisor;
        todo.push((divisor, multiplier));
        todo.push((quotient, multiplier));
    }

    result
}

/// Factorizes a `u128`, using the `u64` path whenever possible.
pub fn factorize_u128(mut n: u128) -> BTreeMap<u128, usize> {
    if let Ok(small) = u64::try_from(n) {
        return factorize_u64(small)
            .into_iter()
            .map(|(prime, exponent)| (u128::from(prime), exponent))
            .collect();
    }

    let mut result = BTreeMap::new();
    let twos = n.trailing_zeros();
    if twos != 0 {
        result.insert(2u128, twos as usize);
        n >>= twos;
    }

    for &prime in SMALL_PRIMES.iter().skip(1) {
        let prime = u128::from(prime);
        if n.is_multiple_of(prime) {
            let mut exponent = 0usize;
            while n.is_multiple_of(prime) {
                n /= prime;
                exponent += 1;
            }
            result.insert(prime, exponent);
        }
        if n == 1 {
            return result;
        }
    }

    if let Ok(small) = u64::try_from(n) {
        for (prime, exponent) in factorize_u64(small) {
            *result
                .entry(u128::from(prime))
                .or_insert(0) += exponent;
        }
        return result;
    }

    let big = factor_big_after_small(BigUint::from(n));
    for (prime, exponent) in big {
        let prime = prime
            .to_u128()
            .expect("a factor of a u128 fits in u128");
        *result.entry(prime).or_insert(0) += exponent;
    }
    result
}

/// Factorizes an arbitrary precision integer.
pub fn factorize_biguint(n: BigUint) -> BTreeMap<BigUint, usize> {
    if let Some(narrow) = n.to_u128() {
        return factorize_u128(narrow)
            .into_iter()
            .map(|(prime, exponent)| {
                (BigUint::from(prime), exponent)
            })
            .collect();
    }

    let mut result = BTreeMap::new();
    let twos = n.trailing_zeros().unwrap_or(0);
    let mut residual = n;
    if twos != 0 {
        result.insert(BigUint::from(2u8), twos as usize);
        residual >>= twos;
    }

    for &prime in SMALL_PRIMES.iter().skip(1) {
        let prime32 = prime as u32;
        if (&residual % prime32).is_zero() {
            let mut exponent = 0usize;
            while (&residual % prime32).is_zero() {
                residual /= prime32;
                exponent += 1;
            }
            result.insert(BigUint::from(prime), exponent);
        }
        if residual.is_one() {
            return result;
        }
    }

    if residual.is_one() {
        return result;
    }
    if let Ok(small) = u64::try_from(&residual) {
        for (prime, exponent) in factorize_u64(small) {
            *result
                .entry(BigUint::from(prime))
                .or_insert(0) += exponent;
        }
        return result;
    }

    for (prime, exponent) in factor_big_after_small(residual) {
        *result.entry(prime).or_insert(0) += exponent;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn factors_small_and_large_values() {
        assert_eq!(
            factorize_u64(4095),
            BTreeMap::from([(3, 2), (5, 1), (7, 1), (13, 1)])
        );
        assert_eq!(
            factorize_u128(158_909_489_063_877_810_457),
            BTreeMap::from([
                (3_401_347, 1),
                (3_861_211, 1),
                (12_099_721, 1)
            ])
        );
        let value: BigUint =
            "56539106683390492137844827055225747632151249167945695848217966183182073341"
                .parse()
                .unwrap();
        assert_eq!(
            factorize_biguint(value),
            BTreeMap::from([(
                "34359738421"
                    .parse::<BigUint>()
                    .unwrap(),
                7
            )])
        );
    }
}
