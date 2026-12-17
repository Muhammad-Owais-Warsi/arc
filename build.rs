fn main() {
    #[cfg(windows)]
    embed_resource::compile("assets/logo/arc.rc", embed_resource::NONE)
        .manifest_optional()
        .expect("the app icon should compile into arc.exe");
}
