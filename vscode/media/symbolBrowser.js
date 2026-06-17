(function () {
  const vscode = acquireVsCodeApi();

  const fonts = window.ICONWIRE_FONTS || {};
  let currentStyle = "outlined";
  let currentFilled = false;
  let currentSize = 24;
  let selectedName = null;

  function injectFontFaces() {
    const style = document.createElement("style");
    const entries = [
      ["outlined", "MaterialSymbolsOutlined"],
      ["rounded", "MaterialSymbolsRounded"],
      ["sharp", "MaterialSymbolsSharp"],
    ];
    style.textContent = entries
      .map(([key, family]) => {
        const uri = fonts[key];
        if (!uri) {
          return "";
        }
        return `@font-face { font-family: '${family}'; src: url('${uri}') format('truetype'); font-weight: normal; font-style: normal; }`;
      })
      .join("\n");
    document.head.appendChild(style);
  }

  function fontFamilyForStyle(style) {
    if (style === "rounded") {
      return "MaterialSymbolsRounded";
    }
    if (style === "sharp") {
      return "MaterialSymbolsSharp";
    }
    return "MaterialSymbolsOutlined";
  }

  function applyGlyphStyle(el) {
    el.style.fontFamily = fontFamilyForStyle(currentStyle);
    el.style.fontVariationSettings = `'FILL' ${currentFilled ? 1 : 0}, 'wght' 400, 'GRAD' 0, 'opsz' ${currentSize}`;
    el.style.fontSize = `${Math.max(currentSize * 2, 28)}px`;
  }

  function renderIcons(icons) {
    const grid = document.getElementById("grid");
    grid.innerHTML = "";
    icons.forEach((icon) => {
      const card = document.createElement("button");
      card.className = "card" + (icon.name === selectedName ? " selected" : "");
      card.type = "button";
      card.innerHTML = `<div class="card-glyph">${icon.glyph || "?"}</div><div class="card-name">${icon.displayName}</div>`;
      applyGlyphStyle(card.querySelector(".card-glyph"));
      card.addEventListener("click", () => {
        selectedName = icon.name;
        vscode.postMessage({ type: "select", name: icon.name });
        [...grid.querySelectorAll(".card")].forEach((node) => node.classList.remove("selected"));
        card.classList.add("selected");
      });
      grid.appendChild(card);
    });
  }

  window.addEventListener("message", (event) => {
    const message = event.data;
    switch (message.type) {
      case "icons":
        renderIcons(message.icons || []);
        break;
      case "preview":
        selectedName = message.name;
        document.getElementById("name").textContent = (message.name || "").replace(/_/g, " ");
        document.getElementById("meta").textContent = `${message.style}${message.filled ? " · filled" : ""} · ${message.size}dp · U+${(message.codepoint || "").toUpperCase()}`;
        document.getElementById("code").textContent = message.code || "";
        const glyph = document.getElementById("glyph");
        glyph.textContent = message.glyph || "?";
        applyGlyphStyle(glyph);
        break;
      case "status":
        document.getElementById("status").textContent = message.message || "";
        break;
    }
  });

  document.getElementById("search").addEventListener("input", (event) => {
    vscode.postMessage({ type: "search", query: event.target.value });
  });

  document.getElementById("style").addEventListener("change", (event) => {
    currentStyle = event.target.value;
    postFilter();
  });

  document.getElementById("filled").addEventListener("change", (event) => {
    currentFilled = event.target.checked;
    postFilter();
  });

  document.getElementById("size").addEventListener("change", (event) => {
    currentSize = Number(event.target.value || 24);
    postFilter();
  });

  document.getElementById("refresh").addEventListener("click", () => {
    vscode.postMessage({ type: "refresh" });
  });

  document.getElementById("insert").addEventListener("click", () => {
    vscode.postMessage({ type: "insert" });
  });

  document.getElementById("importInsert").addEventListener("click", () => {
    vscode.postMessage({ type: "importInsert" });
  });

  function postFilter() {
    vscode.postMessage({
      type: "filter",
      style: currentStyle,
      filled: currentFilled,
      size: currentSize,
    });
  }

  injectFontFaces();
  postFilter();
})();