use super::*;
pub fn run(j: helion_core::cli::Job) -> helion_core::cli::Output {
    let lib = match j.input.as_deref() {
        Some(p) => Library::parse(&std::fs::read(p).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?,
        None => Library::parse(br#"{"spaces":["Personal"],"pages":[{}],"current":0}"#)
            .map_err(|e| e.to_string())?,
    };
    if j.action == "info" {
        return Ok(serde_json::json!({"spaces":lib.spaces,"pages":lib.pages.len(),"current":lib.current+1}).to_string().into_bytes());
    }
    if j.extension() == "json" && j.index.is_none() {
        return serde_json::to_vec(&lib).map_err(|e| e.to_string());
    }
    let page = lib
        .pages
        .get(j.index.unwrap_or(lib.current))
        .ok_or("Page not found")?;
    if j.action == "text" || j.extension() == "txt" {
        return Ok(page.text.as_bytes().to_vec());
    }
    if j.extension() == "html" {
        return Ok(page.html().into_bytes());
    }
    Err("Expected library JSON or a page in HTML or TXT".into())
}
