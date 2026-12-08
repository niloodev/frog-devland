//! Embute o recurso do Windows (ícone do sapinho + versão) no `frog-devland.exe`.
fn main() {
    println!("cargo:rerun-if-changed=assets/frog-devland.rc");
    println!("cargo:rerun-if-changed=assets/frog-devland.ico");
    embed_resource::compile("assets/frog-devland.rc", embed_resource::NONE).manifest_required().expect("recurso do Windows (ícone)");
}
