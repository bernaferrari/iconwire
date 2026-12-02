(function () {
  const vscode = acquireVsCodeApi();
  const $ = (id) => document.getElementById(id);

  const search = $("search");
  const clear = $("clear");
  const styleGroup = $("style");
  const filledToggle = $("filled");
  const sizeSelect = $("size");
  const results = $("results");
  const summary = $("summary");
  const grid = $("grid");
  const catalogScroll = $("catalogScroll");
  const empty = $("empty");
  const progress = $("progress");
  const detail = $("detail");
  const insert = $("insert");
  const addAndInsert = $("importInsert");
  const actions = detail.querySelector(".actions");
  const actionHint = $("actionHint");
  const toast = $("toast");

  const fonts = window.ICONWIRE_FONTS || {};
  const families = { outlined: "MaterialSymbolsOutlined", rounded: "MaterialSymbolsRounded", sharp: "MaterialSymbolsSharp" };

  let currentStyle = "outlined";
  let currentFilled = false;
  let currentSize = 24;
  let selectedName = null;
  let currentCode = "";
  let icons = [];
  let popularCount = 0;
  let total = 0;
  let loaded = false;
  let showNames = true;
  const viewSwitch = $("view");
  const suggestions = $("suggestions");
  const SUGGESTIONS = ["arrow", "person", "settings", "check", "image"];
  let toastTimer;

  function injectFontFaces() {
    const style = document.createElement("style");
    style.textContent = Object.entries(families)
      .filter(([key]) => fonts[key])
      .map(([key, family]) => `@font-face { font-family: '${family}'; src: url('${fonts[key]}') format('truetype'); font-display: block; }`)
      .join("\n");
    document.head.appendChild(style);
  }

  // Glyph appearance is driven by CSS variables so style changes never touch individual tiles.
  function applyAppearance() {
    const root = document.documentElement.style;
    root.setProperty("--glyph-family", `'${families[currentStyle] || families.outlined}'`);
    root.setProperty("--glyph-fill", currentFilled ? "1" : "0");
    root.setProperty("--glyph-opsz", String(currentSize));
    styleGroup.querySelectorAll("[role=radio]").forEach((button) => {
      const checked = button.dataset.value === currentStyle;
      button.setAttribute("aria-checked", String(checked));
      button.tabIndex = checked ? 0 : -1;
    });
    filledToggle.setAttribute("aria-pressed", String(currentFilled));
    if (![...sizeSelect.options].some((option) => option.value === String(currentSize))) {
      const option = new Option(`${currentSize}dp`, String(currentSize));
      const after = [...sizeSelect.options].find((o) => Number(o.value) > currentSize);
      sizeSelect.add(option, after);
    }
    sizeSelect.value = String(currentSize);
    $("sizeValue").textContent = `${currentSize}dp`;
  }

  function postFilter() {
    applyAppearance();
    vscode.postMessage({ type: "filter", style: currentStyle, filled: currentFilled, size: currentSize });
  }

  // ---- Grid rendering ----

  function sectionHeader(label, count) {
    const header = document.createElement("div");
    header.className = "section";
    header.setAttribute("role", "presentation");
    header.textContent = label;
    if (count) {
      const meta = document.createElement("span");
      meta.textContent = count;
      header.appendChild(meta);
    }
    return header;
  }

  function tile(icon) {
    const card = document.createElement("button");
    const selected = icon.name === selectedName;
    card.className = selected ? "card selected" : "card";
    card.type = "button";
    card.dataset.name = icon.name;
    card.title = icon.displayName;
    card.setAttribute("aria-label", icon.displayName);
    card.setAttribute("aria-pressed", String(selected));
    card.tabIndex = -1;
    const glyph = document.createElement("span");
    glyph.className = "g";
    glyph.setAttribute("aria-hidden", "true");
    glyph.textContent = icon.glyph || "?";
    card.appendChild(glyph);
    if (showNames) card.appendChild(nameLabel(icon));
    return card;
  }

  // The real identifier (e.g. arrow_forward_ios), so naming patterns are easy to learn.
  // Matched characters are highlighted; line breaks are allowed after each underscore.
  function nameLabel(icon) {
    const label = document.createElement("span");
    label.className = "card-name";
    label.setAttribute("aria-hidden", "true");
    let position = 0;
    for (const [start, end] of icon.matches || []) {
      appendName(label, icon.name.slice(position, start), false);
      appendName(label, icon.name.slice(start, end), true);
      position = end;
    }
    appendName(label, icon.name.slice(position), false);
    return label;
  }

  function appendName(parent, text, highlighted) {
    if (!text) return;
    const target = highlighted ? parent.appendChild(document.createElement("mark")) : parent;
    for (const part of text.split(/(_)/)) {
      if (!part) continue;
      target.appendChild(document.createTextNode(part));
      if (part === "_") target.appendChild(document.createElement("wbr"));
    }
  }

  function applyNames() {
    document.body.classList.toggle("names", showNames);
    viewSwitch.querySelectorAll("[role=radio]").forEach((button) => {
      const checked = (button.dataset.names === "true") === showNames;
      button.setAttribute("aria-checked", String(checked));
      button.tabIndex = checked ? 0 : -1;
    });
  }

  function renderIcons() {
    const fragment = document.createDocumentFragment();
    for (let i = 0; i < icons.length; i++) {
      if (popularCount > 0 && i === 0) fragment.appendChild(sectionHeader("Popular"));
      if (popularCount > 0 && i === popularCount) {
        fragment.appendChild(sectionHeader("All symbols", total.toLocaleString()));
      }
      fragment.appendChild(tile(icons[i]));
    }
    const first = fragment.querySelector(".card.selected") || fragment.querySelector(".card");
    if (first) first.tabIndex = 0;
    grid.replaceChildren(fragment);
    updateEmpty();
  }

  const scrollLayout = new ResizeObserver(() => {
    const { clientHeight, scrollHeight, scrollTop } = results;
    const max = scrollHeight - clientHeight;
    catalogScroll.hidden = max <= 0;
    if (max <= 0) return;
    catalogScroll.max = String(max);
    catalogScroll.value = String(scrollTop);
    catalogScroll.style.setProperty("--thumb-height", `${Math.max(24, clientHeight ** 2 / scrollHeight)}px`);
  });
  scrollLayout.observe(results);
  scrollLayout.observe(grid);
  results.addEventListener("scroll", () => { catalogScroll.value = String(results.scrollTop); });
  catalogScroll.addEventListener("input", () => { results.scrollTop = catalogScroll.valueAsNumber; });

  function updateEmpty() {
    const showEmpty = loaded && icons.length === 0;
    empty.hidden = !showEmpty;
    if (showEmpty) {
      showEmptyState("No matching symbols", `Nothing matches “${search.value.trim()}”. Try a shorter or broader term:`, false);
      suggestions.replaceChildren(...SUGGESTIONS.map((term) => {
        const chip = document.createElement("button");
        chip.type = "button";
        chip.className = "chip";
        chip.textContent = term;
        chip.addEventListener("click", () => setQuery(term));
        return chip;
      }));
      suggestions.hidden = false;
    }
  }

  function showEmptyState(title, body, withAction) {
    $("emptyTitle").textContent = title;
    $("emptyBody").textContent = body;
    $("emptyAction").hidden = !withAction;
    suggestions.hidden = true;
    empty.hidden = false;
  }

  // ---- Selection & details ----

  function cards() {
    return grid.querySelectorAll(".card");
  }

  function setFocusable(card) {
    const previous = grid.querySelector('.card[tabindex="0"]');
    if (previous) previous.tabIndex = -1;
    card.tabIndex = 0;
  }

  function select(card) {
    const previous = grid.querySelector(".card.selected");
    if (previous && previous !== card) {
      previous.classList.remove("selected");
      previous.setAttribute("aria-pressed", "false");
    }
    setFocusable(card);
    card.classList.add("selected");
    card.setAttribute("aria-pressed", "true");
    selectedName = card.dataset.name;
    vscode.postMessage({ type: "select", name: selectedName });
  }

  function deselect() {
    const previous = grid.querySelector(".card.selected");
    if (previous) {
      previous.classList.remove("selected");
      previous.setAttribute("aria-pressed", "false");
    }
    vscode.postMessage({ type: "deselect" });
  }

  function showActions(target) {
    actions.hidden = !target;
    insert.disabled = !target;
    addAndInsert.hidden = target !== "kotlin";
    addAndInsert.disabled = addAndInsert.hidden;
    actionHint.hidden = !!target;
  }

  function canInsert() {
    return !detail.hidden && !insert.disabled;
  }

  grid.addEventListener("click", (event) => {
    const card = event.target.closest(".card");
    if (card) select(card);
  });

  grid.addEventListener("dblclick", (event) => {
    const card = event.target.closest(".card");
    if (card && canInsert()) vscode.postMessage({ type: "insert" });
  });

  // Geometry-based navigation works with section headers and any column count.
  function neighbour(card, direction) {
    const list = [...cards()];
    const index = list.indexOf(card);
    if (direction === "left") return list[index - 1];
    if (direction === "right") return list[index + 1];
    const top = card.offsetTop;
    const left = card.offsetLeft;
    const step = direction === "down" ? 1 : -1;
    let rowTop = null;
    let best;
    for (let i = index + step; i >= 0 && i < list.length; i += step) {
      const candidate = list[i];
      if (candidate.offsetTop === top) continue;
      if (rowTop === null) rowTop = candidate.offsetTop;
      if (candidate.offsetTop !== rowTop) break;
      if (!best || Math.abs(candidate.offsetLeft - left) < Math.abs(best.offsetLeft - left)) best = candidate;
    }
    return best;
  }

  grid.addEventListener("keydown", (event) => {
    const card = event.target.closest(".card");
    if (!card) return;
    let next;
    switch (event.key) {
      case "ArrowLeft": next = neighbour(card, "left"); break;
      case "ArrowRight": next = neighbour(card, "right"); break;
      case "ArrowUp":
        next = neighbour(card, "up");
        if (!next) { event.preventDefault(); search.focus(); return; }
        break;
      case "ArrowDown": next = neighbour(card, "down"); break;
      case "Home": next = cards()[0]; break;
      case "End": next = grid.lastElementChild; break;
      case "Enter":
        event.preventDefault();
        if (card.classList.contains("selected") && canInsert()) vscode.postMessage({ type: "insert" });
        else select(card);
        return;
      default: return;
    }
    event.preventDefault();
    if (!next) return;
    setFocusable(next);
    next.focus();
    next.scrollIntoView({ block: "nearest" });
    select(next);
  });

  // ---- Toolbar ----

  let searchTimer;
  search.addEventListener("input", () => {
    clear.hidden = !search.value;
    clearTimeout(searchTimer);
    searchTimer = setTimeout(() => {
      results.scrollTop = 0;
      vscode.postMessage({ type: "search", query: search.value });
    }, 60);
  });

  search.addEventListener("keydown", (event) => {
    if (event.key === "ArrowDown") {
      const first = grid.querySelector(".card.selected") || grid.querySelector(".card");
      if (first) { event.preventDefault(); setFocusable(first); first.focus(); }
    } else if (event.key === "Enter") {
      const first = grid.querySelector(".card");
      if (first) { event.preventDefault(); select(first); first.focus(); }
    } else if (event.key === "Escape" && search.value) {
      event.preventDefault();
      event.stopPropagation();
      resetSearch();
    }
  });

  function setQuery(value) {
    search.value = value;
    clear.hidden = !value;
    results.scrollTop = 0;
    vscode.postMessage({ type: "search", query: value });
    search.focus();
  }

  function resetSearch() {
    setQuery("");
  }

  function setShowNames(value) {
    if (value === showNames) return;
    showNames = value;
    applyNames();
    renderIcons();
    vscode.postMessage({ type: "showNames", value });
  }

  viewSwitch.addEventListener("click", (event) => {
    const button = event.target.closest("[role=radio]");
    if (button) setShowNames(button.dataset.names === "true");
  });

  viewSwitch.addEventListener("keydown", (event) => {
    if (!["ArrowLeft", "ArrowRight"].includes(event.key)) return;
    event.preventDefault();
    setShowNames(!showNames);
    viewSwitch.querySelector('[aria-checked="true"]').focus();
  });

  clear.addEventListener("click", resetSearch);

  styleGroup.addEventListener("click", (event) => {
    const button = event.target.closest("[role=radio]");
    if (!button || button.dataset.value === currentStyle) return;
    currentStyle = button.dataset.value;
    postFilter();
  });

  styleGroup.addEventListener("keydown", (event) => {
    if (!["ArrowLeft", "ArrowRight"].includes(event.key)) return;
    event.preventDefault();
    const buttons = [...styleGroup.querySelectorAll("[role=radio]")];
    const index = buttons.findIndex((b) => b.dataset.value === currentStyle);
    const next = buttons[(index + (event.key === "ArrowRight" ? 1 : buttons.length - 1)) % buttons.length];
    currentStyle = next.dataset.value;
    postFilter();
    next.focus();
  });

  filledToggle.addEventListener("click", () => {
    currentFilled = !currentFilled;
    postFilter();
  });

  sizeSelect.addEventListener("change", () => {
    currentSize = Number(sizeSelect.value) || 24;
    postFilter();
  });

  insert.addEventListener("click", () => vscode.postMessage({ type: "insert" }));
  addAndInsert.addEventListener("click", () => vscode.postMessage({ type: "importInsert" }));
  $("copy").addEventListener("click", () => vscode.postMessage({ type: "copy", code: currentCode }));
  $("deselect").addEventListener("click", deselect);
  $("emptyAction").addEventListener("click", () => vscode.postMessage({ type: "refresh" }));

  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && !detail.hidden) {
      deselect();
    } else if (event.key === "/" && document.activeElement !== search && !(event.target instanceof HTMLSelectElement)) {
      event.preventDefault();
      search.focus();
      search.select();
    }
  });

  function showToast(message) {
    toast.textContent = message;
    toast.hidden = false;
    toast.classList.remove("leaving");
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => {
      toast.classList.add("leaving");
      toastTimer = setTimeout(() => { toast.hidden = true; }, 200);
    }, 2200);
  }

  // ---- Extension messages ----

  window.addEventListener("message", (event) => {
    const message = event.data;
    switch (message.type) {
      case "defaults":
        currentStyle = message.style;
        currentFilled = message.filled;
        currentSize = message.size;
        search.value = message.query || "";
        clear.hidden = !search.value;
        if (typeof message.showNames === "boolean") showNames = message.showNames;
        applyNames();
        applyAppearance();
        break;
      case "names":
        if (message.value !== showNames) {
          showNames = message.value;
          applyNames();
          renderIcons();
        }
        break;
      case "icons":
        loaded = true;
        progress.hidden = true;
        icons = message.icons || [];
        popularCount = message.popularCount || 0;
        total = message.total || icons.length;
        search.placeholder = `Search ${total.toLocaleString()} symbols`;
        renderIcons();
        break;
      case "clearPreview":
        selectedName = null;
        currentCode = "";
        detail.hidden = true;
        break;
      case "preview": {
        selectedName = message.name;
        currentCode = message.code || "";
        detail.hidden = false;
        showActions(message.target);
        $("name").textContent = (message.name || "").replace(/_/g, " ");
        $("meta").textContent = `${message.name} · U+${(message.codepoint || "").toUpperCase()}`;
        $("code").textContent = currentCode;
        $("code").title = currentCode;
        $("copy").hidden = !currentCode;
        $("glyph").textContent = message.glyph || "?";
        break;
      }
      case "status":
        switch (message.kind) {
          case "loading":
            progress.hidden = false;
            summary.textContent = "";
            break;
          case "error":
            progress.hidden = true;
            loaded = false;
            grid.replaceChildren();
            summary.textContent = "";
            showEmptyState("Symbols unavailable", message.message || "", true);
            break;
          case "toast":
            showToast(message.message || "");
            break;
          default:
            summary.textContent = popularCount > 0 || icons.length === 0 ? "" : message.message || "";
            summary.hidden = !summary.textContent;
        }
        break;
    }
  });

  applyNames();
  injectFontFaces();
  applyAppearance();
  vscode.postMessage({ type: "ready" });
})();
