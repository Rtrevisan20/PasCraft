//! Põe o ícone e os dados do programa no executável.

fn main() {
    println!("cargo:rerun-if-changed=imagens/icone/pascraft.ico");
    if std::env::var_os("CARGO_CFG_WINDOWS").is_none() {
        return;
    }
    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon("imagens/icone/pascraft.ico")
        .set("ProductName", "PasCraft")
        .set("FileDescription", "PasCraft - IDE de Pascal");
    resource.compile().expect("ícone do executável");
}
