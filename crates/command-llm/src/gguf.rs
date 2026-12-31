//! Pure-Rust binary GGUF v2/v3 header and key-value metadata inspector.
//!
//! Operates strictly read-only with bounded allocation caps to defend against
//! malformed or adversarial GGUF files, using zero `unsafe` code.

use command_core::GgufMetadataSummary;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

use crate::ModelError;

const GGUF_MAGIC: &[u8; 4] = b"GGUF";
const MAX_KV_PAIRS: u64 = 16_384;
const MAX_STRING_BYTES: usize = 65_536;
const MAX_ARRAY_LEN: u64 = 2_000_000;

/// Inspects a `.gguf` file on disk and extracts its version, tensor count, KV count,
/// architecture, model name, context length, and file type.
pub fn inspect_gguf_metadata(path: &Path) -> Result<GgufMetadataSummary, ModelError> {
    let file = File::open(path).map_err(|source| ModelError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let file_size_bytes = file
        .metadata()
        .map_err(|source| ModelError::Io {
            path: path.to_path_buf(),
            source,
        })?
        .len();
    let mut reader = BufReader::new(file);

    let mut magic = [0_u8; 4];
    reader
        .read_exact(&mut magic)
        .map_err(|_| ModelError::InvalidGgufHeader(path.to_path_buf()))?;
    if &magic != GGUF_MAGIC {
        return Err(ModelError::InvalidGgufHeader(path.to_path_buf()));
    }

    let version = read_u32_le(&mut reader, path)?;
    if version != 2 && version != 3 {
        return Err(ModelError::UnsupportedGgufVersion {
            path: path.to_path_buf(),
            version,
        });
    }

    let tensor_count = read_u64_le(&mut reader, path)?;
    let metadata_kv_count = read_u64_le(&mut reader, path)?;
    if metadata_kv_count > MAX_KV_PAIRS {
        return Err(ModelError::MalformedGgufMetadata {
            path: path.to_path_buf(),
            detail: format!(
                "metadata_kv_count {metadata_kv_count} exceeds safety cap {MAX_KV_PAIRS}"
            ),
        });
    }

    let mut architecture: Option<String> = None;
    let mut model_name: Option<String> = None;
    let mut context_length: Option<u32> = None;
    let mut file_type: Option<u32> = None;

    for _ in 0..metadata_kv_count {
        let key = read_gguf_string(&mut reader, path)?;
        let value_type = read_u32_le(&mut reader, path)?;
        match value_type {
            8 => {
                // String
                let val = read_gguf_string(&mut reader, path)?;
                if key == "general.architecture" {
                    architecture = Some(val);
                } else if key == "general.name" {
                    model_name = Some(val);
                }
            }
            4 => {
                // Uint32
                let val = read_u32_le(&mut reader, path)?;
                if key == "general.file_type" {
                    file_type = Some(val);
                } else if key.ends_with(".context_length") {
                    context_length = Some(val);
                }
            }
            10 => {
                // Uint64
                let val = read_u64_le(&mut reader, path)?;
                if key.ends_with(".context_length") {
                    context_length = u32::try_from(val).ok();
                }
            }
            other => {
                skip_gguf_value(&mut reader, other, path)?;
            }
        }
    }

    Ok(GgufMetadataSummary {
        gguf_version: version,
        tensor_count,
        metadata_kv_count,
        architecture,
        model_name,
        context_length,
        file_type,
        file_size_bytes,
    })
}

fn read_u32_le<R: Read>(reader: &mut R, path: &Path) -> Result<u32, ModelError> {
    let mut buf = [0_u8; 4];
    reader
        .read_exact(&mut buf)
        .map_err(|e| ModelError::MalformedGgufMetadata {
            path: path.to_path_buf(),
            detail: e.to_string(),
        })?;
    Ok(u32::from_le_bytes(buf))
}

fn read_u64_le<R: Read>(reader: &mut R, path: &Path) -> Result<u64, ModelError> {
    let mut buf = [0_u8; 8];
    reader
        .read_exact(&mut buf)
        .map_err(|e| ModelError::MalformedGgufMetadata {
            path: path.to_path_buf(),
            detail: e.to_string(),
        })?;
    Ok(u64::from_le_bytes(buf))
}

fn read_gguf_string<R: Read>(reader: &mut R, path: &Path) -> Result<String, ModelError> {
    let len_u64 = read_u64_le(reader, path)?;
    let len = usize::try_from(len_u64).unwrap_or(usize::MAX);
    if len > MAX_STRING_BYTES {
        return Err(ModelError::MalformedGgufMetadata {
            path: path.to_path_buf(),
            detail: format!("GGUF string length {len_u64} exceeds safety cap {MAX_STRING_BYTES}"),
        });
    }
    let mut buf = vec![0_u8; len];
    reader
        .read_exact(&mut buf)
        .map_err(|e| ModelError::MalformedGgufMetadata {
            path: path.to_path_buf(),
            detail: e.to_string(),
        })?;
    String::from_utf8(buf).map_err(|e| ModelError::MalformedGgufMetadata {
        path: path.to_path_buf(),
        detail: format!("invalid UTF-8 in GGUF metadata string: {e}"),
    })
}

fn skip_exact<R: Read>(reader: &mut R, n: u64, path: &Path) -> Result<(), ModelError> {
    let mut limited = reader.take(n);
    let copied = std::io::copy(&mut limited, &mut std::io::sink()).map_err(|e| {
        ModelError::MalformedGgufMetadata {
            path: path.to_path_buf(),
            detail: e.to_string(),
        }
    })?;
    if copied != n {
        return Err(ModelError::MalformedGgufMetadata {
            path: path.to_path_buf(),
            detail: format!("unexpected EOF skipping {n} bytes"),
        });
    }
    Ok(())
}

fn skip_gguf_value<R: Read>(
    reader: &mut R,
    value_type: u32,
    path: &Path,
) -> Result<(), ModelError> {
    match value_type {
        0 | 1 | 7 => skip_exact(reader, 1, path), // u8, i8, bool
        2 | 3 => skip_exact(reader, 2, path),     // u16, i16
        4..=6 => skip_exact(reader, 4, path),     // u32, i32, f32
        8 => {
            let _ = read_gguf_string(reader, path)?;
            Ok(())
        }
        9 => {
            // Array: elem_type (u32) + count (u64)
            let elem_type = read_u32_le(reader, path)?;
            let count = read_u64_le(reader, path)?;
            if count > MAX_ARRAY_LEN {
                return Err(ModelError::MalformedGgufMetadata {
                    path: path.to_path_buf(),
                    detail: format!("GGUF array count {count} exceeds safety cap {MAX_ARRAY_LEN}"),
                });
            }
            for _ in 0..count {
                skip_gguf_value(reader, elem_type, path)?;
            }
            Ok(())
        }
        10..=12 => skip_exact(reader, 8, path), // u64, i64, f64
        unknown => Err(ModelError::MalformedGgufMetadata {
            path: path.to_path_buf(),
            detail: format!("unknown GGUF metadata value type {unknown}"),
        }),
    }
}

/// Helper building a valid minimal binary GGUF v3 payload for deterministic integrity tests.
#[cfg(test)]
pub(crate) fn build_test_gguf_v3(arch: &str, name: &str, ctx: u32) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(GGUF_MAGIC);
    out.extend_from_slice(&3_u32.to_le_bytes()); // version 3
    out.extend_from_slice(&0_u64.to_le_bytes()); // tensor_count
    out.extend_from_slice(&3_u64.to_le_bytes()); // 3 kv pairs

    let write_str = |buf: &mut Vec<u8>, s: &str| {
        buf.extend_from_slice(&(s.len() as u64).to_le_bytes());
        buf.extend_from_slice(s.as_bytes());
    };

    write_str(&mut out, "general.architecture");
    out.extend_from_slice(&8_u32.to_le_bytes());
    write_str(&mut out, arch);

    write_str(&mut out, "general.name");
    out.extend_from_slice(&8_u32.to_le_bytes());
    write_str(&mut out, name);

    write_str(&mut out, &format!("{arch}.context_length"));
    out.extend_from_slice(&4_u32.to_le_bytes());
    out.extend_from_slice(&ctx.to_le_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[test]
    fn parses_real_gguf_v3_binary_metadata() -> Result<(), Box<dyn std::error::Error>> {
        let mut tmp = NamedTempFile::new()?;
        let bytes = build_test_gguf_v3("qwen2", "Qwen2.5-1.5B-Instruct", 4096);
        tmp.write_all(&bytes)?;
        tmp.flush()?;

        let meta = inspect_gguf_metadata(tmp.path())?;
        assert_eq!(meta.gguf_version, 3);
        assert_eq!(meta.architecture.as_deref(), Some("qwen2"));
        assert_eq!(meta.model_name.as_deref(), Some("Qwen2.5-1.5B-Instruct"));
        assert_eq!(meta.context_length, Some(4096));
        Ok(())
    }

    #[test]
    fn rejects_invalid_magic_and_truncated_gguf_files() -> Result<(), Box<dyn std::error::Error>> {
        let mut bad = NamedTempFile::new()?;
        bad.write_all(b"NOT_GGUF_DATA")?;
        bad.flush()?;
        assert!(matches!(
            inspect_gguf_metadata(bad.path()),
            Err(ModelError::InvalidGgufHeader(_))
        ));

        let mut trunc = NamedTempFile::new()?;
        trunc.write_all(b"GGUF\x03\x00\x00\x00\x00")?;
        trunc.flush()?;
        assert!(matches!(
            inspect_gguf_metadata(trunc.path()),
            Err(ModelError::MalformedGgufMetadata { .. })
        ));
        Ok(())
    }
}
