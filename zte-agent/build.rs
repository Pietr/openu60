//! 构建脚本：确保 web-dist/index.html 存在。
//! server.rs 通过 include_str! 嵌入 Web 管理面板（vite 构建产物）。
//! 若前端未构建，生成占位页，保证 cargo 编译永远成功。

use std::fs;
use std::path::Path;

const PLACEHOLDER: &str = r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>OpenU60 Admin Panel</title>
<style>
  body{font-family:system-ui,-apple-system,sans-serif;
       background:#0b0f17;color:#cbd5e1;display:flex;min-height:100vh;
       align-items:center;justify-content:center;margin:0}
  .box{max-width:560px;padding:2rem;text-align:center;line-height:1.8}
  code{background:#1e293b;padding:.15em .45em;border-radius:6px;color:#67e8f9}
  h1{font-size:1.3rem}
</style>
</head>
<body><div class="box">
  <h1>Web Admin Panel Not Built / Panel WWW nie został zbudowany</h1>
  <p>This <code>zte-agent</code> binary embeds the placeholder page.</p>
  <p>Build the frontend first and recompile:<br><code>cd web-admin &amp;&amp; pnpm install &amp;&amp; pnpm build</code></p>
  <p>REST API remains active: <code>POST /api/auth/login</code></p>
</div></body>
</html>"#;

fn main() {
    let dir = Path::new("web-dist");
    let index = dir.join("index.html");
    if !index.exists() {
        fs::create_dir_all(dir).expect("failed to create web-dist directory");
        fs::write(&index, PLACEHOLDER).expect("failed to write placeholder index.html");
    }
    // 前端重新构建后触发重编译（include_str! 也会跟踪，双保险）
    println!("cargo:rerun-if-changed={}", index.display());
    println!("cargo:rerun-if-env-changed=OPENU60_CHANNEL");
    println!("cargo:rerun-if-env-changed=OPENU60_FORK_PUBLIC_KEY");
    println!("cargo:rerun-if-env-changed=OPENU60_FORK_REPO");
    println!("cargo:rerun-if-env-changed=OPENU60_VERSION");
    println!("cargo:rerun-if-env-changed=OPENU60_BUILD");

    // Fail-closed compile check for production OpenU60 International OTA builds:
    // an `intl` release binary MUST embed a valid 32-byte (64-hex-char) Ed25519 public key.
    if std::env::var("OPENU60_CHANNEL").as_deref() == Ok("intl") {
        let key = std::env::var("OPENU60_FORK_PUBLIC_KEY").unwrap_or_default();
        let trimmed = key.trim();
        assert!(
            trimmed.len() == 64 && trimmed.bytes().all(|b| b.is_ascii_hexdigit()),
            "OPENU60_CHANNEL=intl requires a valid 64-hex-char OPENU60_FORK_PUBLIC_KEY"
        );
    }
}
