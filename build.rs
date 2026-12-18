fn main() {
    #[cfg(windows)]
    {
        let resource = match std::env::var("PROFILE").as_deref() {
            Ok("release") => "assets/logo/arc.rc",
            _ => "assets/logo/arc-dev.rc",
        };
        embed_resource::compile(resource, embed_resource::NONE)
            .manifest_optional()
            .expect("the app icon should compile into arc.exe");
    }
}
