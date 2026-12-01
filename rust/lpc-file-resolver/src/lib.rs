use std::slice;

const NO_MATCH: i32 = -1;
const INVALID_INPUT: i32 = -2;

struct Reader<'a> {
    data: &'a [u8],
    offset: usize,
}

impl<'a> Reader<'a> {
    fn number(&mut self) -> Option<usize> {
        let end = self.offset.checked_add(4)?;
        let bytes = self.data.get(self.offset..end)?.try_into().ok()?;
        self.offset = end;
        Some(u32::from_le_bytes(bytes) as usize)
    }

    fn string(&mut self) -> Option<&'a [u8]> {
        let len = self.number()?.checked_mul(2)?;
        let end = self.offset.checked_add(len)?;
        let result = self.data.get(self.offset..end)?;
        self.offset = end;
        Some(result)
    }
}

fn resolve_input(data: &[u8]) -> i32 {
    let mut reader = Reader { data, offset: 0 };
    let Some(count) = reader.number() else {
        return INVALID_INPUT;
    };
    let Some(wanted_album) = reader.string() else {
        return INVALID_INPUT;
    };
    let Some(wanted_file) = reader.string() else {
        return INVALID_INPUT;
    };
    let Some(loose_album) = reader.string() else {
        return INVALID_INPUT;
    };
    let Some(loose_file) = reader.string() else {
        return INVALID_INPUT;
    };
    let mut normalized = None;
    let mut loose = None;
    let mut normalized_count = 0;
    let mut loose_count = 0;
    let mut normalized_truthy = false;

    for index in 0..count {
        let (Some(album), Some(file), Some(album_loose), Some(file_loose)) = (
            reader.string(),
            reader.string(),
            reader.string(),
            reader.string(),
        ) else {
            return INVALID_INPUT;
        };
        let Some(truthy) = reader.number() else {
            return INVALID_INPUT;
        };
        if truthy > 1 {
            return INVALID_INPUT;
        }
        if album == wanted_album && file == wanted_file {
            normalized = Some(index);
            normalized_count += 1;
            normalized_truthy = truthy == 1;
        }
        if album_loose == loose_album && file_loose == loose_file {
            loose = Some(index);
            loose_count += 1;
        }
    }
    if reader.offset != data.len() {
        return INVALID_INPUT;
    }
    let result = if normalized_count == 1 && normalized_truthy {
        normalized
    } else if loose_count == 1 {
        loose
    } else {
        None
    };
    result
        .and_then(|index| i32::try_from(index).ok())
        .unwrap_or(NO_MATCH)
}

#[no_mangle]
pub extern "C" fn allocate(len: usize) -> *mut u8 {
    Box::into_raw(vec![0u8; len].into_boxed_slice()) as *mut u8
}

/// # Safety
/// `ptr` and `len` must come from a live allocation returned by `allocate`.
#[no_mangle]
pub unsafe extern "C" fn deallocate(ptr: *mut u8, len: usize) {
    drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)));
}

/// # Safety
/// `ptr` must point to `len` initialized bytes in a live allocation.
#[no_mangle]
pub unsafe extern "C" fn resolve(ptr: *const u8, len: usize) -> i32 {
    resolve_input(slice::from_raw_parts(ptr, len))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(wanted: [&str; 4], entries: &[[&str; 4]]) -> Vec<u8> {
        let mut bytes = (entries.len() as u32).to_le_bytes().to_vec();
        fn field(bytes: &mut Vec<u8>, field: &str) {
            let chars: Vec<_> = field.encode_utf16().collect();
            bytes.extend_from_slice(&(chars.len() as u32).to_le_bytes());
            for c in chars {
                bytes.extend_from_slice(&c.to_le_bytes());
            }
        }
        for value in wanted {
            field(&mut bytes, value);
        }
        for entry in entries {
            for value in entry {
                field(&mut bytes, value);
            }
            bytes.extend_from_slice(&1u32.to_le_bytes());
        }
        bytes
    }

    const WANTED: [&str; 4] = ["album", "track.mp3", "album", "trackmp3"];

    #[test]
    fn finds_unique_normalized_match() {
        assert_eq!(resolve_input(&input(WANTED, &[WANTED])), 0);
    }

    #[test]
    fn normalized_match_takes_precedence_over_loose_matches() {
        let loose = ["album", "track mp3", "album", "trackmp3"];
        assert_eq!(resolve_input(&input(WANTED, &[loose, WANTED])), 1);
    }

    #[test]
    fn falls_back_to_a_unique_loose_match() {
        let loose = ["album", "track mp3", "album", "trackmp3"];
        assert_eq!(resolve_input(&input(WANTED, &[loose])), 0);
    }

    #[test]
    fn rejects_ambiguous_matches_and_wrong_album() {
        let loose = ["album", "track mp3", "album", "trackmp3"];
        assert_eq!(resolve_input(&input(WANTED, &[WANTED, WANTED])), NO_MATCH);
        assert_eq!(resolve_input(&input(WANTED, &[loose, loose])), NO_MATCH);
        assert_eq!(
            resolve_input(&input(
                WANTED,
                &[["other", "track.mp3", "other", "trackmp3"]]
            )),
            NO_MATCH
        );
        assert_eq!(resolve_input(&input(WANTED, &[])), NO_MATCH);
    }

    #[test]
    fn supports_unicode_and_embedded_nuls() {
        let wanted = ["café\0😀", "เพลง.mp3", "cafe", "mp3"];
        assert_eq!(resolve_input(&input(wanted, &[wanted])), 0);
    }

    #[test]
    fn rejects_truncated_and_extra_input() {
        let bytes = input(WANTED, &[WANTED]);
        for end in 0..bytes.len() {
            assert_eq!(resolve_input(&bytes[..end]), INVALID_INPUT);
        }
        let mut extra = bytes;
        extra.push(0);
        assert_eq!(resolve_input(&extra), INVALID_INPUT);
        assert_eq!(resolve_input(&u32::MAX.to_le_bytes()), INVALID_INPUT);
    }
}
