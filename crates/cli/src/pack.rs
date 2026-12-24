//! YAML in, one validated pack out.
use brinkline_core::pack::Pack;
use serde_json::{json, Map, Value};
use std::path::Path;

fn read(p: &Path) -> Result<Value, String> {
    let s = std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?;
    serde_yaml_ng::from_str(&s).map_err(|e| format!("{}: {e}", p.display()))
}
pub fn load(dir: &str) -> Result<Pack, String> {
    if dir.ends_with(".json") {
        return Pack::from_json(&std::fs::read_to_string(dir).map_err(|e| format!("{dir}: {e}"))?);
    }
    let d = Path::new(dir);
    let mut all = Map::new();
    let mut files: Vec<_> = std::fs::read_dir(d)
        .map_err(|e| format!("{dir}: {e}"))?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().map_or(false, |x| x == "yaml"))
        .collect();
    files.sort();
    if files.is_empty() {
        return Err(format!("{dir}: no YAML files"));
    }
    for f in files {
        match read(&f)? {
            Value::Object(m) => {
                for (k, v) in m {
                    if all.insert(k.clone(), v).is_some() && k != "pack" {
                        return Err(format!("{}: `{k}` is defined twice", f.display()));
                    }
                }
            }
            _ => return Err(format!("{}: expected a mapping", f.display())),
        }
    }
    let mut sc = vec![];
    if let Ok(rd) = std::fs::read_dir(d.join("scenarios")) {
        let mut fs: Vec<_> = rd
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.extension().map_or(false, |x| x == "yaml"))
            .collect();
        fs.sort();
        for f in fs {
            sc.push(read(&f)?);
        }
    }
    all.insert("scenarios".into(), Value::Array(sc));
    all.entry("pack").or_insert(json!(d.file_name().and_then(|x| x.to_str()).unwrap_or("dev")));
    serde_json::from_value(Value::Object(all)).map_err(|e| format!("{dir}: {e}"))
}
