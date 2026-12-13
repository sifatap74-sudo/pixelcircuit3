import http from "node:http";
import fs from "node:fs";
import path from "node:path";

const PORT = 3000;
const HOST = "0.0.0.0";
const ROOT = process.cwd();

function escapeHtml(value) {
  return String(value)
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");
}

function readCargoMeta() {
  try {
    const raw = fs.readFileSync(path.join(ROOT, "Cargo.toml"), "utf8");
    const nameMatch = raw.match(/^\s*name\s*=\s*"([^"]+)"/m);
    const verMatch = raw.match(/^\s*version\s*=\s*"([^"]+)"/m);
    const descMatch = raw.match(/^\s*description\s*=\s*"([^"]+)"/m);
    return {
      name: nameMatch?.[1] ?? "pixelcircuit",
      version: verMatch?.[1] ?? "0.1.0",
      description:
        descMatch?.[1] ??
        "Native cross-platform educational electronics simulator in Rust and SDL2",
    };
  } catch {
    return {
      name: "pixelcircuit",
      version: "0.1.0",
      description:
        "Native cross-platform educational electronics simulator in Rust and SDL2",
    };
  }
}

function listTestSuites() {
  try {
    return fs
      .readdirSync(path.join(ROOT, "tests"))
      .filter((f) => f.endsWith(".rs"))
      .sort();
  } catch {
    return [];
  }
}

function renderHtml() {
  const meta = readCargoMeta();
  const suites = listTestSuites();
  const suiteItems = suites
    .map((name) => `<li><code>${escapeHtml(name)}</code></li>`)
    .join("");

  const docxPath = path.join(ROOT, "PixelCircuit_Component_Audit_Report.docx");
  const hasDocx = fs.existsSync(docxPath);
  const reportSection = hasDocx
    ? `<p><a class="btn" href="/PixelCircuit_Component_Audit_Report.docx" download="PixelCircuit_Component_Audit_Report.docx">Download Full Component Audit Report (.docx)</a></p>`
    : "";

  return `<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>PixelCircuit — Native Rust + SDL2 Electronics Simulator</title>
  <style>
    :root {
      color-scheme: dark;
      --bg: #0d1117;
      --panel: #161b22;
      --border: #30363d;
      --text: #e6edf3;
      --muted: #8b949e;
      --accent: #38bdf8;
      --green: #34d399;
      --mono: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
      --sans: system-ui, -apple-system, Segoe UI, Roboto, sans-serif;
    }
    * { box-sizing: border-box; }
    body {
      margin: 0;
      min-height: 100vh;
      background: var(--bg);
      color: var(--text);
      font-family: var(--sans);
      line-height: 1.55;
      padding: 32px 20px;
    }
    .wrap { max-width: 880px; margin: 0 auto; display: grid; gap: 20px; }
    .card {
      background: var(--panel);
      border: 1px solid var(--border);
      border-radius: 10px;
      padding: 22px 24px;
    }
    h1 { margin: 0 0 8px; font-size: 1.5rem; letter-spacing: -0.01em; }
    h2 { margin: 0 0 12px; font-size: 1.05rem; color: var(--accent); }
    p { margin: 0 0 12px; color: var(--muted); }
    p:last-child { margin-bottom: 0; }
    code, pre { font-family: var(--mono); font-size: 0.88rem; }
    pre {
      margin: 10px 0 0;
      padding: 12px 14px;
      background: #090d13;
      border: 1px solid var(--border);
      border-radius: 8px;
      overflow-x: auto;
      color: var(--green);
    }
    .btn {
      display: inline-block;
      margin-top: 4px;
      padding: 9px 15px;
      background: #1d4ed8;
      color: #ffffff;
      text-decoration: none;
      font-weight: 600;
      font-size: 0.9rem;
      border-radius: 7px;
      border: 1px solid #3b82f6;
    }
    .btn:hover { background: #2563eb; }
    .grid {
      display: grid;
      grid-template-columns: repeat(auto-fit, minmax(260px, 1fr));
      gap: 16px;
    }
    ul {
      margin: 0;
      padding-left: 18px;
      columns: 2;
      column-gap: 24px;
      color: var(--muted);
    }
    li { margin-bottom: 4px; break-inside: avoid; }
    .meta { font-family: var(--mono); font-size: 0.85rem; color: var(--accent); }
  </style>
</head>
<body>
  <main class="wrap">
    <section class="card">
      <div class="meta">${escapeHtml(meta.name)} v${escapeHtml(meta.version)}</div>
      <h1>PixelCircuit</h1>
      <p>${escapeHtml(meta.description)}</p>
      <p>This repository implements a native Rust desktop workbench using <code>SDL2</code> and <code>SDL2_ttf</code> (<code>Cargo.toml</code>, <code>src/main.rs</code>). Because the AI Studio preview container runs Node.js without Rust or X11/Wayland SDL2 desktop libraries, this server keeps the port-3000 preview endpoint active while preserving the native codebase intact.</p>
      ${reportSection}
    </section>

    <section class="grid">
      <div class="card">
        <h2>Local Desktop Setup (Debian / Linux)</h2>
        <pre>sudo apt-get update
sudo apt-get install -y build-essential pkg-config libsdl2-dev libsdl2-ttf-dev</pre>
      </div>
      <div class="card">
        <h2>Build, Test &amp; Launch</h2>
        <pre>cargo test --all-targets
cargo build --bin pixelcircuit
cargo run --bin pixelcircuit</pre>
      </div>
    </section>

    <section class="card">
      <h2>Architecture &amp; Headless Test Suites (${suites.length} files in <code>tests/</code>)</h2>
      <p>Core electrical models, netlist compilation, MNA/transient solvers, AVR ATmega328P co-simulation, optics, and <code>.pxc</code> persistence reside in <code>src/core/</code> and <code>src/sim/</code>. UI, procedural sprites, and SDL2 event routing reside in <code>src/app/</code>, <code>src/render/</code>, <code>src/ui/</code>, and <code>src/main.rs</code>.</p>
      <ul>${suiteItems}</ul>
    </section>
  </main>
</body>
</html>`;
}

const server = http.createServer((req, res) => {
  const url = (req.url || "/").split("?")[0];
  if (url === "/health" || url === "/api/health") {
    res.writeHead(200, { "Content-Type": "application/json; charset=utf-8" });
    res.end(JSON.stringify({ ok: true, app: "pixelcircuit", runtime: "native-rust-sdl2" }));
    return;
  }

  if (url === "/PixelCircuit_Component_Audit_Report.docx") {
    const docxPath = path.join(ROOT, "PixelCircuit_Component_Audit_Report.docx");
    if (fs.existsSync(docxPath)) {
      const data = fs.readFileSync(docxPath);
      res.writeHead(200, {
        "Content-Type":
          "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "Content-Disposition":
          'attachment; filename="PixelCircuit_Component_Audit_Report.docx"',
        "Content-Length": String(data.length),
      });
      res.end(data);
      return;
    }
    res.writeHead(404, { "Content-Type": "text/plain; charset=utf-8" });
    res.end("Report file not found.");
    return;
  }

  res.writeHead(200, { "Content-Type": "text/html; charset=utf-8" });
  res.end(renderHtml());
});

server.listen(PORT, HOST, () => {
  console.log(`PixelCircuit preview server listening on http://${HOST}:${PORT}`);
});
