//! SHA-256 by Windows' own cryptography (`BCrypt`), a piece at a time.

use std::fmt::Write as _;

use windows::Win32::Security::Cryptography::{
    BCRYPT_HASH_HANDLE, BCRYPT_SHA256_ALG_HANDLE, BCryptCreateHash,
    BCryptDestroyHash, BCryptFinishHash, BCryptHashData,
};

/// Bytes in a SHA-256.
const LENGTH: usize = 32;

/// A hash being worked out.
pub struct Sha256(BCRYPT_HASH_HANDLE);

impl Sha256 {
    /// Starts one.
    ///
    /// # Errors
    ///
    /// A message when Windows can't.
    pub fn new() -> Result<Self, String> {
        let mut handle = BCRYPT_HASH_HANDLE::default();
        // SAFETY: the algorithm is one of Windows' constants, `handle` is a
        // valid place to write to, and Windows makes its own buffer.
        unsafe {
            BCryptCreateHash(
                BCRYPT_SHA256_ALG_HANDLE,
                &raw mut handle,
                None,
                None,
                0,
            )
        }
        .ok()
        .map_err(|e| e.message())?;
        Ok(Self(handle))
    }

    /// Adds `bytes` to what's hashed.
    ///
    /// # Errors
    ///
    /// A message when Windows can't.
    pub fn add(&mut self, bytes: &[u8]) -> Result<(), String> {
        // SAFETY: the handle is valid until it's dropped.
        unsafe { BCryptHashData(self.0, bytes, 0) }
            .ok()
            .map_err(|e| e.message())
    }

    /// The hash in lowercase hexadecimal.
    ///
    /// # Errors
    ///
    /// A message when Windows can't.
    pub fn finish(self) -> Result<String, String> {
        let mut hash = [0_u8; LENGTH];
        // SAFETY: the handle is valid, and the output is as long as a
        // SHA-256 is.
        unsafe { BCryptFinishHash(self.0, &mut hash, 0) }
            .ok()
            .map_err(|e| e.message())?;
        let mut text = String::new();
        for byte in hash {
            // Writing to a String can't fail.
            let _ = write!(text, "{byte:02x}");
        }
        Ok(text)
    }
}

impl Drop for Sha256 {
    fn drop(&mut self) {
        // SAFETY: the handle came from `BCryptCreateHash` and is destroyed
        // once. Nothing can be done if it fails.
        let _ = unsafe { BCryptDestroyHash(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use super::Sha256;

    #[test]
    fn hashes_in_pieces() {
        let mut hash = Sha256::new().unwrap();
        hash.add(b"a").unwrap();
        hash.add(b"bc").unwrap();
        // The standard's own example.
        assert_eq!(
            hash.finish().unwrap(),
            "ba7816bf8f01cfea414140de5dae2223\
             b00361a396177a9cb410ff61f20015ad"
        );
    }
}
