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
  const empty = $("empty");
  const progress = $("progress");
  const detail = $("detail");
  const insert = $("insert");
  const addMultiple = $("addMultiple");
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
  let savedCount = 0;
  let total = 0;
  let loaded = false;
  let showNames = true;
  let rendered = 0;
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
    styleGroup.value = currentStyle;
    $("styleValue").textContent = styleGroup.selectedOptions[0].text;
    filledToggle.setAttribute("aria-pressed", String(currentFilled));
    if (![...sizeSelect.options].some((option) => option.value === String(currentSize))) {
      const option = new Option(`${currentSize}dp`, String(currentSize));
      const after = [...sizeSelect.options].find((o) => Number(o.value) > currentSize);
      sizeSelect.add(option, after);
    }
    sizeSelect.value = String(currentSize);
    $("sizeValue").textContent = `${currentSize} dp`;
  }

  function postFilter() {
    applyAppearance();
    if (!detail.hidden) insert.disabled = true;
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

  function nameLabel(icon) {
    const label = document.createElement("span");
    label.className = "card-name";
    label.setAttribute("aria-hidden", "true");
    const name = icon.displayName.replace(/ (\d+)$/, "\u00a0$1");
    let position = 0;
    for (const [start, end] of icon.matches || []) {
      label.append(name.slice(position, start));
      const mark = document.createElement("mark");
      mark.textContent = name.slice(start, end);
      label.append(mark);
      position = end;
    }
    label.append(name.slice(position));
    return label;
  }

  function applyNames() {
    document.body.classList.toggle("names", showNames);
    viewSwitch.setAttribute("aria-pressed", String(showNames));
    viewSwitch.title = showNames ? "Hide icon names" : "Show icon names";
  }

  // Only build the next rows as the viewport approaches them. Preserve
  // the selected item on layout changes and support jumping to End.
  function appendIcons(end) {
    const fragment = document.createDocumentFragment();
    for (; rendered < Math.min(end, icons.length); rendered++) {
      if (savedCount && rendered === 0) fragment.appendChild(sectionHeader("Favorites & recent"));
      if (popularCount > savedCount && rendered === savedCount) fragment.appendChild(sectionHeader("Popular"));
      if (popularCount > 0 && rendered === popularCount) {
        fragment.appendChild(sectionHeader("All symbols", total.toLocaleString()));
      }
      fragment.appendChild(tile(icons[rendered]));
    }
    grid.appendChild(fragment);
  }

  function renderIcons() {
    const selectedIndex = icons.findIndex(icon => icon.name === selectedName);
    rendered = 0;
    grid.replaceChildren();
    appendIcons(Math.max(120, selectedIndex + 1));
    const selected = grid.querySelector(".card.selected");
    const first = selected || grid.querySelector(".card");
    if (first) first.tabIndex = 0;
    if (selected) selected.scrollIntoView({ block: "nearest" });
    updateEmpty();
  }

  function loadMore() {
    if (rendered < icons.length && results.scrollTop + results.clientHeight + 400 >= results.scrollHeight) {
      appendIcons(rendered + 120);
    }
  }
  results.addEventListener("scroll", loadMore, { passive: true });
  const resize = new ResizeObserver(loadMore);
  resize.observe(grid);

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
    if (selectedName === card.dataset.name && !detail.hidden) return;
    selectedName = card.dataset.name;
    insert.disabled = true;
    vscode.postMessage({ type: "select", name: selectedName });
  }

  function deselect() {
    const previous = grid.querySelector(".card.selected");
    if (previous) {
      previous.classList.remove("selected");
      previous.setAttribute("aria-pressed", "false");
    }
    if (previous && detail.contains(document.activeElement)) previous.focus();
    vscode.postMessage({ type: "deselect" });
  }

  function showActions({ target, needsImport, checking, hint, retry }) {
    $("retryPreview").hidden = !retry;
    actions.hidden = !target;
    insert.disabled = !target || !!checking;
    insert.textContent = checking ? "Checking…" : needsImport ? "Add & insert" : "Insert icon";
    addMultiple.hidden = target !== "flutter";
    addMultiple.disabled = addMultiple.hidden || !!checking;
    actionHint.textContent = hint || "Open a Kotlin or Flutter Dart file to insert this icon.";
    actionHint.hidden = !!target;
  }

  function canInsert() {
    return !grid.inert && !detail.hidden && !insert.disabled;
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
    if (direction === "down" || direction === "right") loadMore();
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
      case "End": appendIcons(icons.length); next = grid.lastElementChild; break;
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
  let pendingKey;

  function beginSearch() {
    clearTimeout(searchTimer);
    pendingKey = undefined;
    grid.inert = true;
  }

  function focusResult(key) {
    const selected = key === "ArrowDown" && grid.querySelector(".card.selected");
    const card = selected || grid.querySelector(".card");
    if (!card) return;
    if (key === "Enter") select(card);
    else setFocusable(card);
    card.focus();
  }

  search.addEventListener("blur", () => { pendingKey = undefined; });
  search.addEventListener("input", () => {
    clear.hidden = !search.value;
    beginSearch();
    searchTimer = setTimeout(() => {
      results.scrollTop = 0;
      vscode.postMessage({ type: "search", query: search.value });
    }, 60);
  });

  search.addEventListener("keydown", (event) => {
    if (event.isComposing) return;
    if (event.key === "ArrowDown" || event.key === "Enter") {
      event.preventDefault();
      if (grid.inert) pendingKey = event.key;
      else focusResult(event.key);
    } else if (event.key === "Escape" && search.value) {
      event.preventDefault();
      event.stopPropagation();
      resetSearch();
    }
  });

  function setQuery(value) {
    beginSearch();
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

  viewSwitch.addEventListener("click", () => setShowNames(!showNames));
  clear.addEventListener("click", resetSearch);
  styleGroup.addEventListener("change", () => {
    currentStyle = styleGroup.value;
    postFilter();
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
  addMultiple.addEventListener("click", () => vscode.postMessage({ type: "addMultiple" }));
  $("copy").addEventListener("click", () => vscode.postMessage({ type: "copy", code: currentCode }));
  $("favorite").addEventListener("click", () => vscode.postMessage({ type: "favorite" }));
  $("deselect").addEventListener("click", deselect);
  $("retryPreview").addEventListener("click", () => vscode.postMessage({ type: "retryPreview" }));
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
        if (!grid.inert) search.value = message.query || "";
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
        if (message.query !== search.value) break;
        grid.inert = false;
        loaded = true;
        progress.hidden = true;
        icons = message.icons || [];
        savedCount = message.savedCount || 0;
        popularCount = message.popularCount || 0;
        total = message.total || icons.length;
        search.placeholder = `Search ${total.toLocaleString()} symbols`;
        renderIcons();
        if (pendingKey) focusResult(pendingKey);
        pendingKey = undefined;
        break;
      case "clearPreview":
        selectedName = null;
        currentCode = "";
        detail.hidden = true;
        break;
      case "preview": {
        selectedName = message.name;
        currentCode = message.code || "";
        const opening = detail.hidden;
        detail.hidden = false;
        if (opening) requestAnimationFrame(() => grid.querySelector(".card.selected")?.scrollIntoView({ block: "nearest" }));
        showActions(message);
        $("favorite").setAttribute("aria-pressed", String(!!message.favorite));
        $("favorite").title = message.favorite ? "Remove from favorites" : "Add to favorites";
        const status = message.needsImport ? "New" : "Installed";
        const destination = message.destination
          ? `${status} · ${message.backend}\n${message.destination}` : "";
        $("name").textContent = (message.name || "").replace(/_/g, " ");
        $("name").title = `${message.name} · U+${(message.codepoint || "").toUpperCase()}`;
        $("code").textContent = message.checking ? "Checking project…" : currentCode;
        $("code").title = destination ? `${currentCode} · ${destination}` : currentCode;
        $("code").closest(".snippet").hidden = !currentCode && !message.checking;
        insert.title = destination;
        insert.setAttribute("aria-description", destination);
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
            pendingKey = undefined;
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
            if (message.kind === "count" && message.query !== search.value) break;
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
