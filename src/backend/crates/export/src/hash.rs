//! The content hash in export file names: `name!00_<hash>`.
//!
//! The hash is the MD5 of the file, in base64 without padding and with `-`
//! for `/` so it fits in a path. MD5 is no protection against a forged file
//! on its own; here it ties each file to the index, which comes over HTTPS
//! from Digital Extremes' own host.

use std::fmt;

/// The prefix before the hash in an export file name.
const PREFIX: &str = "00_";
/// The export's base64 alphabet: standard, with `-` in place of `/`.
const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+-";

/// The MD5 an export file name gives for the file's contents.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ContentHash([u8; 16]);

impl ContentHash {
    /// The hash in the suffix of an export file name (`00_` and 22
    /// characters), or `None` when it is not one.
    pub fn parse(suffix: &str) -> Option<ContentHash> {
        let encoded = suffix.strip_prefix(PREFIX)?.as_bytes();
        if encoded.len() != 22 {
            return None;
        }
        let mut bits: u32 = 0;
        let mut count = 0;
        let mut bytes = [0u8; 16];
        let mut at = 0;
        for &c in encoded {
            let value = ALPHABET.iter().position(|&a| a == c)? as u32;
            bits = (bits << 6) | value;
            count += 6;
            if count >= 8 {
                count -= 8;
                if at == bytes.len() {
                    return None;
                }
                bytes[at] = (bits >> count) as u8;
                at += 1;
            }
        }
        // 22 characters carry 132 bits; the 4 left over must be zero, or two
        // spellings would name one hash.
        (at == bytes.len() && bits & ((1 << count) - 1) == 0).then_some(ContentHash(bytes))
    }

    /// The hash of `bytes`.
    pub fn of(bytes: &[u8]) -> ContentHash {
        ContentHash(md5(bytes))
    }

    /// The hash as 32 lowercase hex digits: unlike the export's base64, safe
    /// as a file name on a file system that ignores case.
    pub fn to_hex(&self) -> String {
        self.0.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    /// Whether `bytes` have this hash.
    pub fn matches(&self, bytes: &[u8]) -> bool {
        md5(bytes) == self.0
    }
}

/// The suffix as export file names write it: `00_` and 22 characters.
impl fmt::Display for ContentHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(PREFIX)?;
        let mut bits: u32 = 0;
        let mut count = 0;
        for &byte in &self.0 {
            bits = (bits << 8) | u32::from(byte);
            count += 8;
            while count >= 6 {
                count -= 6;
                let c = ALPHABET[((bits >> count) & 63) as usize];
                write!(f, "{}", c as char)?;
            }
        }
        let c = ALPHABET[((bits << (6 - count)) & 63) as usize];
        write!(f, "{}", c as char)
    }
}

/// MD5 as RFC 1321 defines it.
fn md5(input: &[u8]) -> [u8; 16] {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5,
        9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10,
        15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    // floor(abs(sin(i + 1)) * 2^32)
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613,
        0xfd469501, 0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193,
        0xa679438e, 0x49b40821, 0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d,
        0x02441453, 0xd8a1e681, 0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
        0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a, 0xfffa3942, 0x8771f681, 0x6d9d6122,
        0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, 0x289b7ec6, 0xeaa127fa,
        0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665, 0xf4292244,
        0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb,
        0xeb86d391,
    ];

    let mut state: [u32; 4] = [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476];
    let bit_len = (input.len() as u64).wrapping_mul(8);
    let mut message = input.to_vec();
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&bit_len.to_le_bytes());

    for block in message.chunks_exact(64) {
        let mut m = [0u32; 16];
        for (word, bytes) in m.iter_mut().zip(block.chunks_exact(4)) {
            *word = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        }
        let [mut a, mut b, mut c, mut d] = state;
        for i in 0..64 {
            let (f, g) = match i / 16 {
                0 => ((b & c) | (!b & d), i),
                1 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                2 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let rotated = a
                .wrapping_add(f)
                .wrapping_add(K[i])
                .wrapping_add(m[g])
                .rotate_left(S[i]);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(rotated);
        }
        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
    }

    let mut digest = [0u8; 16];
    for (out, word) in digest.chunks_exact_mut(4).zip(state) {
        out.copy_from_slice(&word.to_le_bytes());
    }
    digest
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: [u8; 16]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn md5_matches_the_rfc_1321_test_suite() {
        let cases = [
            ("", "d41d8cd98f00b204e9800998ecf8427e"),
            ("a", "0cc175b9c0f1b6a831c399e269772661"),
            ("abc", "900150983cd24fb0d6963f7d28e17f72"),
            ("message digest", "f96b697d7cb7938d525a2f31aaf161d0"),
            (
                "abcdefghijklmnopqrstuvwxyz",
                "c3fcd3d76192e4007dfb496cca67e13b",
            ),
            (
                "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789",
                "d174ab98d277d9f5a5611c2c9f419d9f",
            ),
            (
                "12345678901234567890123456789012345678901234567890123456789012345678901234567890",
                "57edf4a22be3c955ac49da2e2107b67a",
            ),
        ];
        for (input, want) in cases {
            assert_eq!(hex(md5(input.as_bytes())), want, "{input:?}");
        }
    }

    #[test]
    fn a_hash_reads_and_writes_as_the_export_names_it() {
        // The suffix of a real manifest name; its MD5 has a `/`, written `-`.
        let suffix = "00_y10Y6QId+-io-dCB3GMEmg";
        let hash = ContentHash::parse(suffix).unwrap();
        assert_eq!(hash.to_string(), suffix);
        assert_eq!(
            ContentHash::of(b"abc").to_string(),
            "00_kAFQmDzST7DWlj99KOF-cg"
        );
        assert_eq!(
            ContentHash::of(b"abc").to_hex(),
            "900150983cd24fb0d6963f7d28e17f72"
        );
        assert!(ContentHash::parse("00_kAFQmDzST7DWlj99KOF-cg")
            .unwrap()
            .matches(b"abc"));
    }

    #[test]
    fn anything_but_a_hash_suffix_is_refused() {
        for suffix in [
            "",
            "00_",
            "01_kAFQmDzST7DWlj99KOF-cg",
            "00_kAFQmDzST7DWlj99KOF/cg",
            "00_kAFQmDzST7DWlj99KOF-c",
            "00_kAFQmDzST7DWlj99KOF-cgA",
            // The last character carries 4 bits that must be zero.
            "00_kAFQmDzST7DWlj99KOF-ch",
        ] {
            assert_eq!(ContentHash::parse(suffix), None, "{suffix:?}");
        }
    }
}
