import {
  Fragment,
  useEffect,
  useRef,
  useState,
  useMemo,
  useSyncExternalStore,
} from "react";
import { ArrowDown, Check, Copy, Search, X } from "lucide-react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { Switch } from "@base-ui/react/switch";
import { Button } from "./components/ui/button";
import { names, initial, batch } from "./catalog.json";

export function Glyph({ path }: { path?: string }) {
  return (
    <svg viewBox="0 -960 960 960" fill="currentColor" aria-hidden="true">
      <path d={path} />
    </svg>
  );
}

export function CopyButton({
  value,
  label,
}: {
  value: string;
  label?: string;
}) {
  const [state, setState] = useState("");
  useEffect(() => {
    if (state) {
      const id = setTimeout(() => setState(""), 2000);
      return () => clearTimeout(id);
    }
  }, [state]);
  return (
    <Button
      variant="ghost"
      size={label ? "default" : "icon"}
      aria-label={state || label || "Copy command"}
      title={state || label || "Copy command"}
      onClick={async () => {
        try {
          await navigator.clipboard.writeText(value);
          setState("Copied");
        } catch {
          setState("Copy failed");
        }
      }}
    >
      {state === "Copied" ? <Check /> : <Copy />}
      {label && (state || label)}
      <span className="sr-only" aria-live="polite">
        {state}
      </span>
    </Button>
  );
}

const aliases: Record<string, string> = {
  heart: "favorite",
  house: "home",
  gear: "settings",
  bell: "notifications",
  trash: "delete",
  email: "mail",
  user: "person",
};
const compact = "(max-width: 980px)";
function subscribeLayout(update: () => void) {
  const media = matchMedia(compact);
  media.addEventListener("change", update);
  return () => media.removeEventListener("change", update);
}
function findSymbols(query: string) {
  const results = names
    .map((_, i) => i)
    .filter((i) => names[i].includes(query) || names[i] === aliases[query]);
  const exact = results.findIndex(
    (i) => names[i] === query || names[i] === aliases[query],
  );
  if (exact > 0) results.unshift(...results.splice(exact, 1));
  return results;
}
type Chunks = Record<string, [string, string][]>;
function chunk(style: string, index: number) {
  return style + "-" + Math.floor(index / batch);
}

export function Playground() {
  const [search, setSearch] = useState("");
  const [style, setStyle] = useState("outlined");
  const [filled, setFilled] = useState(false);
  const viewport = useRef<HTMLDivElement>(null);
  const [selected, select] = useState(1);
  const [data, setData] = useState<Chunks>({});
  const [failed, setFailed] = useState(false);
  const input = useRef<HTMLInputElement>(null);
  const query = search.toLowerCase().trim().replace(/[ -]+/g, "_");
  const results = useMemo(() => findSymbols(query), [query]);
  const narrow = useSyncExternalStore(
    subscribeLayout,
    () => matchMedia(compact).matches,
    () => false,
  );
  const columns = narrow ? 6 : 8;
  const rowHeight = narrow ? 56 : 70;
  const rows = useVirtualizer({
    count: Math.ceil(results.length / columns),
    getScrollElement: () => viewport.current,
    estimateSize: () => rowHeight,
    initialRect: { width: 670, height: 304 },
    overscan: 3,
  });
  useEffect(() => rows.measure(), [rows, rowHeight]);
  const visible = rows.getVirtualItems();
  const active = selected >= 0 ? selected : results[0];
  const icons = visible.flatMap(({ index }) =>
    results.slice(index * columns, (index + 1) * columns),
  );
  if (active !== undefined) icons.push(active);
  const name = names[active];
  const missing = [
    ...new Set(
      icons
        .filter((i) => !(style === "outlined" && !filled && initial[i]))
        .map((i) => chunk(style, i)),
    ),
  ]
    .filter((key) => !data[key])
    .join(",");
  useEffect(() => {
    if (!missing) return;
    const controller = new AbortController();
    Promise.all(
      missing.split(",").map(async (key) => {
        const response = await fetch("/symbols/" + key + ".json", {
          signal: controller.signal,
        });
        if (!response.ok) throw Error();
        return [key, await response.json()];
      }),
    )
      .then((entries) =>
        setData((prev) => ({ ...prev, ...Object.fromEntries(entries) })),
      )
      .catch(() => {
        if (!controller.signal.aborted) setFailed(true);
      });
    return () => controller.abort();
  }, [missing, failed]);
  useEffect(() => {
    function focus(e: KeyboardEvent) {
      if (
        e.key === "/" &&
        !e.metaKey &&
        !e.ctrlKey &&
        document.activeElement !== input.current
      ) {
        e.preventDefault();
        input.current?.focus();
      }
    }
    window.addEventListener("keydown", focus);
    return () => window.removeEventListener("keydown", focus);
  }, []);
  function path(i: number) {
    return (
      data[chunk(style, i)]?.[i % batch]?.[Number(filled)] ??
      (style === "outlined" && !filled ? initial[i] : undefined)
    );
  }
  const command =
    "iconwire import " +
    name +
    (style === "outlined" ? "" : " --style " + style) +
    (filled ? " --filled" : "") +
    " --dry-run";
  function reset(value: string) {
    setSearch(value);
    if (viewport.current) viewport.current.scrollTop = 0;
    select(value ? -1 : 1);
  }
  return (
    <section id="playground" aria-label="Material Symbols playground">
      <div className="tools">
        <label className="search">
          <Search size={19} />
          <input
            ref={input}
            aria-label="Search symbols"
            placeholder="Search symbols..."
            value={search}
            onChange={(e) => reset(e.target.value)}
          />
          {search ? (
            <button
              aria-label="Clear search"
              onClick={() => {
                reset("");
                input.current?.focus();
              }}
            >
              <X size={17} />
            </button>
          ) : (
            <kbd>/</kbd>
          )}
        </label>
        <div className="styles" role="group" aria-label="Symbol style">
          {["outlined", "rounded", "sharp"].map((s) => (
            <button
              key={s}
              aria-pressed={s === style}
              onClick={() => setStyle(s)}
            >
              {s}
            </button>
          ))}
        </div>
        <label className="fill">
          Fill{" "}
          <Switch.Root
            className="switch"
            checked={filled}
            onCheckedChange={setFilled}
          >
            <Switch.Thumb />
          </Switch.Root>
        </label>
      </div>
      {name ? (
        <div className="workbench">
          <div className="browser">
            <div
              ref={viewport}
              className="results"
              role="region"
              aria-label="Scroll through symbols"
              tabIndex={0}
            >
              <div
                style={{ height: rows.getTotalSize(), position: "relative" }}
              >
                {visible.map((row) => (
                  <div
                    key={row.key}
                    className="grid-icons"
                    style={{
                      height: row.size,
                      transform: "translateY(" + row.start + "px)",
                      gridTemplateColumns:
                        "repeat(" + columns + ",minmax(0,1fr))",
                    }}
                  >
                    {results
                      .slice(row.index * columns, (row.index + 1) * columns)
                      .map((i) => (
                        <button
                          key={i}
                          aria-label={names[i]}
                          title={names[i]}
                          aria-pressed={active === i}
                          onClick={() => select(i)}
                        >
                          <Glyph path={path(i)} />
                        </button>
                      ))}
                  </div>
                ))}
              </div>
            </div>
            <div className="result-count">
              <span aria-live="polite">
                {results.length.toLocaleString("en-US")}{" "}
                {results.length === 1 ? "symbol" : "symbols"}
              </span>
              {results.length > columns * 4 &&
                !rows.scrollOffset &&
                !failed && (
                  <span className="ml-auto flex items-center gap-1">
                    Scroll to browse <ArrowDown size={14} />
                  </span>
                )}
              {failed && missing && (
                <button onClick={() => setFailed(false)}>
                  Retry loading icons
                </button>
              )}
            </div>
          </div>
          <aside>
            <div className="preview">
              <Glyph path={path(active)} />
            </div>
            <strong>{name}</strong>
            <div className="command">
              <code>
                {command.split(" ").map((token, i) => (
                  <Fragment key={i}>
                    {i > 0 ? " " : ""}
                    <span>{token}</span>
                  </Fragment>
                ))}
              </code>
              <CopyButton key={command} value={command} />
            </div>
          </aside>
        </div>
      ) : (
        <div className="empty">
          No symbols found.
          <Button variant="outline" onClick={() => reset("")}>
            Clear search
          </Button>
        </div>
      )}
    </section>
  );
}
