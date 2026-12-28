fn main() {
    println!("cargo::rerun-if-changed=ui/dist");
    if !std::path::Path::new("ui/dist/index.html").exists() {
        println!("cargo::error=The pages are not built yet. Run `npm ci` and `npm run build` in the folder ui first.");
    }
}
