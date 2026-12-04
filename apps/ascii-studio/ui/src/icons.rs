//! Iconos SVG monocromos (trazo actual, estilo Lucide).

pub fn svg(name: &str) -> String {
    let body = match name {
        "move" => "M5 9l-3 3 3 3M9 5l3-3 3 3M15 19l-3 3-3-3M19 9l3 3-3 3M2 12h20M12 2v20",
        "pencil" => "M12 20h9M16.5 3.5a2.12 2.12 0 0 1 3 3L7 19l-4 1 1-4Z",
        "eraser" => "m7 21-4.3-4.3a1 1 0 0 1 0-1.4l10-10a1 1 0 0 1 1.4 0l4.3 4.3a1 1 0 0 1 0 1.4L11 21H7ZM22 21H7M5 12l6 6",
        "fill" => "m19 11-8-8-8.6 8.6a2 2 0 0 0 0 2.8l5.2 5.2a2 2 0 0 0 2.8 0L19 11ZM5 2l5 5M2 13h15M22 20a2 2 0 1 1-4 0c0-1.5 2-4 2-4s2 2.5 2 4Z",
        "gradient" => "M3 21h18M6 18h12M9 15h6M12 12V3M9 6l3-3 3 3",
        "text" => "M4 7V4h16v3M9 20h6M12 4v16",
        "shape" => "M3 3h7v7H3zM14 14h7v7h-7zM17.5 3a3.5 3.5 0 1 1 0 7 3.5 3.5 0 0 1 0-7Z",
        "marquee" => "M4 3h3M11 3h2M17 3h3M21 7v3M21 14v3M21 21h-3M14 21h-3M7 21H4M3 17v-3M3 10V7",
        "lasso" => "M7 21c-3 0-5-2.2-5-5 0-3.9 4.5-7 10-7s10 3.1 10 7c0 3.4-3.4 6-7.6 6.8M7 21c-1.7 0-3-1.3-3-3s1.3-3 3-3 3 1.3 3 3-1.3 3-3 3Z",
        "wand" => "m15 4 5 5L7 22H2v-5L15 4ZM15 4l5 5M6 2v4M4 4h4M19 2v3M17.5 3.5h3",
        "object" => "M4 8V4h4M20 8V4h-4M4 16v4h4M20 16v4h-4M9 10h6v4H9z",
        "eyedropper" => "m2 22 1-1h3l9-9M3 21v-3l9-9M15 6l3 3M14 7l6-6 3 3-6 6-3-3Z",
        "hand" => "M18 11V6a2 2 0 0 0-4 0v5M14 10V4a2 2 0 0 0-4 0v6M10 10.5V6a2 2 0 1 0-4 0v8M18 8a2 2 0 1 1 4 0v6a8 8 0 0 1-8 8h-2a8 8 0 0 1-8-8v-1a2 2 0 0 1 4 0",
        "zoom" => "M11 19a8 8 0 1 0 0-16 8 8 0 0 0 0 16ZM21 21l-4.3-4.3M8 11h6M11 8v6",
        "layers" => "m12 2 9 5-9 5-9-5 9-5ZM3 12l9 5 9-5M3 17l9 5 9-5",
        "sliders" => "M4 21v-7M4 10V3M12 21v-9M12 8V3M20 21v-5M20 12V3M1 14h6M9 8h6M17 16h6",
        "history" => "M3 12a9 9 0 1 0 3-6.7L3 8M3 3v5h5M12 7v5l3 2",
        "download" => "M12 3v12M7 10l5 5 5-5M4 21h16",
        "plus" => "M12 5v14M5 12h14",
        "copy" => "M8 8h12v12H8zM4 16V4h12",
        "trash" => "M3 6h18M8 6V3h8v3M6 6l1 15h10l1-15M10 10v7M14 10v7",
        "eye" => "M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7S2 12 2 12ZM12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6Z",
        "eye-off" => "M3 3l18 18M10.6 10.6a3 3 0 0 0 4.2 4.2M9.9 5.2A10.4 10.4 0 0 1 12 5c6.5 0 10 7 10 7a17 17 0 0 1-3.2 4M6.1 6.1C3.5 8 2 12 2 12s3.5 7 10 7a10 10 0 0 0 4-.8",
        "lock" => "M6 11h12v10H6zM9 11V7a3 3 0 0 1 6 0v4",
        "unlock" => "M6 11h12v10H6zM9 11V7a3 3 0 0 1 5.8-1",
        "merge" => "M12 3v18M7 8l5-5 5 5M7 16l5 5 5-5",
        "flatten" => "M4 4h16v16H4zM4 9h16M9 9v11",
        "up" => "M12 19V5M5 12l7-7 7 7",
        "down" => "M12 5v14M19 12l-7 7-7-7",
        "grid" => "M3 3h18v18H3zM3 9h18M3 15h18M9 3v18M15 3v18",
        "ruler" => "M3 15 15 3l6 6L9 21l-6-6ZM7 11l2 2M10 8l2 2M13 5l2 2",
        "checker" => "M3 3h6v6H3zM15 3h6v6h-6zM9 9h6v6H9zM3 15h6v6H3zM15 15h6v6h-6z",
        "fit" => "M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5",
        "image" => "M3 3h18v18H3zM8.5 10a1.5 1.5 0 1 0 0-3 1.5 1.5 0 0 0 0 3ZM21 16l-5-5-9 9",
        "undo" => "M9 14 4 9l5-5M4 9h10a6 6 0 0 1 0 12h-3",
        "redo" => "m15 14 5-5-5-5M20 9H10a6 6 0 0 0 0 12h3",
        "close" => "M6 6l12 12M18 6 6 18",
        "menu" => "M3 6h18M3 12h18M3 18h18",
        "sparkles" => "M12 3l1.5 4.5L18 9l-4.5 1.5L12 15l-1.5-4.5L6 9l4.5-1.5L12 3ZM19 15l.8 2.2L22 18l-2.2.8L19 21l-.8-2.2L16 18l2.2-.8L19 15Z",
        "file" => "M14 2H6v20h12V6l-4-4ZM14 2v4h4",
        "info" => "M12 22a10 10 0 1 0 0-20 10 10 0 0 0 0 20ZM12 16v-4M12 8h.01",
        _ => "M4 4h16v16H4z",
    };
    format!(
        "<svg viewBox=\"0 0 24 24\" width=\"100%\" height=\"100%\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.6\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\">{body}</svg>"
    )
}

pub fn logo_ascii() -> &'static str {
    r"    ___   _____ _______ ____
   /   | / ___//  _/  _/ /  __ \
  / /| | \__ \ / / / // / /_/ /
 / ___ |___/ // // // / ____/
/_/  |_/____/___/___/_/_/    "
}
