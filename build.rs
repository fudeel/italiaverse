//! Puts every file of `languages/` into the program. A new language is a new file there.
use std::{env, fmt::Write, fs, path::Path};

fn main() {
    println!("cargo:rerun-if-changed=languages");
    let folder = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("languages");
    // The browser gets the language of the player from the host. English is there without one.
    let browser = env::var("CARGO_CFG_TARGET_ARCH").is_ok_and(|arch| arch == "wasm32");
    let mut files: Vec<_> = fs::read_dir(&folder)
        .expect("Missing the folder languages")
        .map(|file| file.unwrap().path())
        .filter(|path| path.extension().is_some_and(|x| x == "json"))
        .filter(|path| !browser || path.file_stem().is_some_and(|name| name == "en"))
        .collect();
    files.sort();
    let mut code = String::from("&[");
    for path in files {
        let name = path.file_stem().unwrap().to_str().unwrap();
        write!(code, "({name:?}, include_str!({:?})),", path.display()).unwrap();
    }
    let output = Path::new(&env::var("OUT_DIR").unwrap()).join("languages.rs");
    fs::write(output, code + "]").unwrap();
}
