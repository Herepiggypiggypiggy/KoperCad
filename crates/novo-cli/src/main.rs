//! `kopercad-cli`: see the crate documentation in `lib.rs`.

fn main() {
    // In a portable folder the tool and the program share one `data` folder.
    novo_storage::profile::use_portable_folder();
    let code = novo_cli::run(
        std::env::args_os(),
        &mut std::io::stdout().lock(),
        &mut std::io::stderr().lock(),
    );
    std::process::exit(code);
}
