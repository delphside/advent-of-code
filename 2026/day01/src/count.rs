//! Counts how often each id appears in the input.
//!
//! The input is checked as it is read, and a malformed file stops the run
//! with a message rather than giving a wrong answer.

use crate::Count;

/// Length of the count table. Ids are below 1000; a power of two lets the
/// fast paths mask an id with `SLOTS - 1`, which keeps every index in range
/// without a bounds check, even for a bad record decoded before the check
/// rejects it. Slots from 1000 up stay 0.
pub(crate) const SLOTS: usize = 1024;

/// Records per block: 8 four-byte records fill one 256-bit vector.
#[cfg(target_arch = "x86_64")]
const LANES: usize = 8;

/// Returns the number of times each id appears in `input`, a list of
/// `N`-digit ids, one per line.
///
/// Three-digit ids are read 8 records at a time with AVX2 where the CPU has
/// it, and otherwise one record at a time with the same checks in plain
/// integer arithmetic. What is left after the last whole record or block,
/// and the two-digit example, is read line by line.
///
/// # Panics
///
/// If a line is not `N` ASCII digits followed by `\n` (the last line may
/// lack its `\n`; a blank line anywhere, the last included, is refused), or
/// if the input has more lines than a [`Count`] can hold.
pub(crate) fn count<const N: usize>(input: &[u8]) -> [Count; SLOTS] {
    assert!(
        (input.len() + 1) / (N + 1) <= Count::MAX as usize,
        "too many lines for a {}-bit count",
        Count::BITS
    );
    let mut counts = [0; SLOTS];
    let rest = if N == 3 {
        #[cfg(target_arch = "x86_64")]
        if is_x86_feature_detected!("avx2") {
            // SAFETY: the CPU has AVX2, checked on the line above. Built with
            // `-C target-cpu=native` on an AVX2 machine, the check is the
            // constant `true` and costs nothing.
            unsafe { count_records_avx2(input, &mut counts) }
        } else {
            count_records(input, &mut counts)
        }
        #[cfg(not(target_arch = "x86_64"))]
        count_records(input, &mut counts)
    } else {
        input
    };
    count_lines::<N>(rest, &mut counts);
    counts
}

/// Counts the whole 32-byte blocks of three-digit records into `counts`, and
/// returns the bytes after the last whole block, with AVX2: one 256-bit
/// vector holds a block of 8 records.
///
/// - **Check:** XOR with `"000\n"` turns valid bytes into 0 to 9 (digits) and
///   0 (newline), so a byte is valid when its unsigned maximum with
///   `[9, 9, 9, 0]` is that limit. Each block's failures are ORed into one
///   vector, tested once after the loop.
/// - **Decode:** `vpmaddubsw` multiplies the bytes by `[100, 10, 1, 0]` and
///   adds neighbouring pairs into `d0*100 + d1*10` and `d2`, and `vpmaddwd`
///   adds those two into the id: 8 ids at once.
/// - **Count:** the 8 ids are stored and counted one at a time, as AVX2 has
///   no way to add to 8 addresses at once.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
fn count_records_avx2<'a>(input: &'a [u8], counts: &mut [Count; SLOTS]) -> &'a [u8] {
    use std::arch::x86_64::{
        __m256i, _mm256_cmpeq_epi8, _mm256_loadu_si256, _mm256_madd_epi16, _mm256_maddubs_epi16,
        _mm256_max_epu8, _mm256_or_si256, _mm256_set1_epi16, _mm256_set1_epi32,
        _mm256_setzero_si256, _mm256_storeu_si256, _mm256_testz_si256, _mm256_xor_si256,
    };

    let (blocks, rest) = input.as_chunks::<{ 4 * LANES }>();
    // Each constant is one record's four bytes, little-endian, in every lane.
    let zeros_and_newline = _mm256_set1_epi32(0x0a30_3030);
    let limit = _mm256_set1_epi32(0x0009_0909);
    let weights = _mm256_set1_epi32(0x0001_0a64);
    let ones = _mm256_set1_epi16(1);
    let mut bad = _mm256_setzero_si256();
    let mut ids = [0u32; LANES];
    for block in blocks {
        // SAFETY: `block` is 32 bytes, the width of the unaligned load.
        let bytes = unsafe { _mm256_loadu_si256(block.as_ptr().cast::<__m256i>()) };
        let v = _mm256_xor_si256(bytes, zeros_and_newline);
        let valid = _mm256_cmpeq_epi8(_mm256_max_epu8(v, limit), limit);
        bad = _mm256_or_si256(bad, _mm256_xor_si256(valid, _mm256_cmpeq_epi8(v, v)));
        let decoded = _mm256_madd_epi16(_mm256_maddubs_epi16(v, weights), ones);
        // SAFETY: `ids` is 8 `u32`s, 32 bytes, the width of the unaligned
        // store.
        unsafe { _mm256_storeu_si256(ids.as_mut_ptr().cast::<__m256i>(), decoded) };
        for id in ids {
            counts[id as usize & (SLOTS - 1)] += 1;
        }
    }
    assert!(
        _mm256_testz_si256(bad, bad) == 1,
        "a line is not three digits and a newline"
    );
    rest
}

/// Does what [`count_records_avx2`] does, one record at a time, for a CPU
/// without AVX2, such as the one CI builds for.
///
/// Each record `ddd\n` is read as one little-endian `u32`. XOR with
/// `0x0a30_3030` turns the digits into 0 to 9 and the newline into 0. The
/// check below adds at most 6 to a nibble of at most 15, so nothing carries
/// from one byte into the next, and one mask test checks all four bytes.
fn count_records<'a>(input: &'a [u8], counts: &mut [Count; SLOTS]) -> &'a [u8] {
    let (records, rest) = input.as_chunks::<4>();
    let mut bad = 0u32;
    for record in records {
        let v = u32::from_le_bytes(*record) ^ 0x0a30_3030;
        // A byte is bad if its high nibble is set, or, for a digit, if its
        // low nibble is above 9 (adding 6 then carries into bit 4).
        bad |= (v & 0xfff0_f0f0) | (((v & 0x000f_0f0f) + 0x0006_0606) & 0x0010_1010);
        let id = (v & 0xff) * 100 + ((v >> 8) & 0xff) * 10 + ((v >> 16) & 0xff);
        counts[id as usize & (SLOTS - 1)] += 1;
    }
    assert!(bad == 0, "a line is not three digits and a newline");
    rest
}

/// Counts `N`-digit lines one by one into `counts`: the example, and the
/// lines after the input's last whole record or block.
fn count_lines<const N: usize>(input: &[u8], counts: &mut [Count; SLOTS]) {
    // A lone newline left after the last record is a blank last line.
    assert!(input != b"\n", "a line is not {N} digits");
    let input = input.strip_suffix(b"\n").unwrap_or(input);
    if input.is_empty() {
        return;
    }
    for line in input.split(|&b| b == b'\n') {
        assert!(
            line.len() == N && line.iter().all(u8::is_ascii_digit),
            "a line is not {N} digits"
        );
        let id = line
            .iter()
            .fold(0usize, |id, b| 10 * id + usize::from(b - b'0'));
        counts[id] += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 1,001 three-digit ids, so the fast paths leave a tail for
    /// `count_lines`; every id from 100 to 999 appears, some several times.
    fn list(final_newline: bool) -> Vec<u8> {
        let mut text: String = (0..1001)
            .map(|i| format!("{}\n", 100 + (i * 7) % 900))
            .collect();
        if !final_newline {
            text.pop();
        }
        text.into_bytes()
    }

    fn by_lines(input: &[u8]) -> [Count; SLOTS] {
        let mut counts = [0; SLOTS];
        count_lines::<3>(input, &mut counts);
        counts
    }

    fn by_records(input: &[u8]) -> [Count; SLOTS] {
        let mut counts = [0; SLOTS];
        let rest = count_records(input, &mut counts);
        count_lines::<3>(rest, &mut counts);
        counts
    }

    #[test]
    fn every_path_counts_the_same() {
        for final_newline in [true, false] {
            let input = list(final_newline);
            let mut expected = [0; SLOTS];
            for i in 0..1001 {
                expected[100 + (i * 7) % 900] += 1;
            }
            assert_eq!(by_lines(&input), expected);
            assert_eq!(by_records(&input), expected);
            assert_eq!(count::<3>(&input), expected);
        }
    }

    #[test]
    fn two_digit_ids_are_read_line_by_line() {
        let counts = count::<2>(b"57\n57\n43");
        assert_eq!(
            (counts[57], counts[43], counts.iter().sum::<Count>()),
            (2, 1, 3)
        );
    }

    /// Bad bytes at the start (in a block), near the end (in the tail), and
    /// in a newline's place; `:` is one past `9`, so only the low-nibble
    /// check catches it. Then a trailing blank line, after a whole number
    /// of blocks and after a part block.
    fn bad_inputs() -> Vec<Vec<u8>> {
        let mut bad = Vec::new();
        for (at, byte) in [
            (1, b'a'),
            (5, b':'),
            (4 * 1000 + 1, b':'),
            (4 * 1000 + 2, b'/'),
            (4 * 10 + 3, b'7'),
        ] {
            let mut input = list(true);
            input[at] = byte;
            bad.push(input);
        }
        for lines in [1000, 1001] {
            let mut input = list(true);
            input.truncate(4 * lines);
            input.push(b'\n');
            bad.push(input);
        }
        bad
    }

    #[test]
    fn count_rejects_bad_input() {
        for input in bad_inputs() {
            assert!(std::panic::catch_unwind(|| count::<3>(&input)).is_err());
        }
    }

    #[test]
    fn count_records_rejects_bad_input() {
        for input in bad_inputs() {
            assert!(std::panic::catch_unwind(|| by_records(&input)).is_err());
        }
    }
}
