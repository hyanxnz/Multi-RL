fn main() {
    println!("cargo:rerun-if-changed=pad.cpp");
    println!("cargo:rerun-if-changed=vendor");
    if cfg!(feature = "vigem") && std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        let client = "vendor/ViGEmClient";
        cc::Build::new()
            .cpp(true)
            .files(["pad.cpp", "vendor/ViGEmClient/src/ViGEmClient.cpp"])
            .include(format!("{client}/include"))
            .include(format!("{client}/src"))
            .define("UNICODE", None)
            .define("_UNICODE", None)
            .flag("/std:c++17")
            .flag("/EHsc")
            // The client is kept as published, with its own warnings.
            .warnings(false)
            .compile("pf_vigem");
        println!("cargo:rustc-link-lib=setupapi");
    }
}
