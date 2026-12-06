// Puts the RM icon and product name on the Windows .exe. Other systems skip this.
fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "RM Browser");
        res.set("FileDescription", "RM Browser");
        if let Err(e) = res.compile() {
            println!("cargo:warning=could not add the Windows icon: {e}");
        }
    }
}
