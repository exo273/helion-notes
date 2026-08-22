use super::*;
use std::sync::{Arc, OnceLock};
use webkit6::prelude::*;

const PRINT: &str = r#"<meta http-equiv="Content-Security-Policy" content="default-src 'none';img-src data:;style-src 'unsafe-inline'">
<style>
*{-webkit-print-color-adjust:exact;print-color-adjust:exact;box-sizing:border-box}
body{max-width:none;margin:0;padding:0;color:#242432;background:white;font:11pt/1.5 "Liberation Sans","DejaVu Sans",sans-serif;overflow-wrap:anywhere}
h1{font-size:22pt;line-height:1.18;margin:0 0 5mm;padding:0 0 4mm;border-bottom:1px solid #dedce6}
h1,h3{break-after:avoid}
article{orphans:2;widows:2}
figure,article>div,tr,img{break-inside:avoid;page-break-inside:avoid}
figure{margin:3mm 0;text-align:center}
img{max-width:100%;max-height:210mm;object-fit:contain}
.cover{width:100%;height:34mm;display:block;object-fit:cover;border-radius:9px;margin-bottom:6mm}
pre{white-space:pre-wrap;overflow-wrap:anywhere;padding:3mm;background:#f3f3f7;font-size:9.5pt;border-radius:6px}
table{table-layout:fixed;width:100%;font-size:10pt;margin:3mm 0}
td,th{padding:1.7mm;overflow-wrap:anywhere;vertical-align:top}
</style>"#;
fn html(p: &Page) -> String {
    let cover = if p.cover {
        let png = library::art(p).save_to_png_bytes();
        format!(
            "<img class='cover' alt='' src='data:image/png;base64,{}'>",
            glib::base64_encode(&png)
        )
    } else {
        String::new()
    };
    p.html().replacen("<h1>", &format!("{PRINT}{cover}<h1>"), 1)
}
struct Temp(gio::File);
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = self.0.delete(gio::Cancellable::NONE);
    }
}
fn printer() -> Result<String, String> {
    // Refuse to fall back to a default (potentially physical) printer.
    let found = Arc::new(OnceLock::new());
    let localized = glib::dgettext(Some("gtk40"), "Print to File").to_string();
    let capture = found.clone();
    gtk::enumerate_printers(
        move |p| {
            if p.is_virtual()
                && p.accepts_pdf()
                && (p.name() == "Print to File" || p.name().as_str() == localized)
            {
                let _ = capture.set(p.name().to_string());
                true
            } else {
                false
            }
        },
        true,
    );
    found
        .get()
        .cloned()
        .ok_or("GTK no encontró la impresora virtual de archivos.".into())
}
