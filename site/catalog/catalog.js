import { clearView, renderPublicCards, renderPublicCategories, renderPublicGallery, renderPublicHero } from "./ui/store.js";

const grid = document.querySelector("#catalog-grid");
const filters = document.querySelector("#categories");
const count = document.querySelector("#result-count");
const query = document.querySelector("#query");
const locale = document.querySelector("#locale");
const browse = document.querySelector("#catalog-browse");
const detail = document.querySelector("#extension-body");
const showcase = document.querySelector("#showcase");
const current = { extensions: [], category: "all", selected: null, focusId: null, scroll: 0, registry: "", categories: [] };
const categoryNames = new Map([
  ["all", "All"], ["editors", "Editors"], ["knowledge", "Knowledge"], ["projects", "Projects"],
  ["productivity", "Productivity"], ["integrations", "Integrations"], ["automation", "Automation"],
]);
const categoryName = (id) => categoryNames.get(id) ?? id.replace(/[-_]/g, " ").replace(/^./, c => c.toUpperCase());
const normalized = (s) => s.normalize("NFKD").replace(/\p{Diacritic}/gu, "").toLowerCase();
const text = (tag, value, className) => {
  const node = document.createElement(tag);
  if (value) node.textContent = value;
  if (className) node.className = className;
  return node;
};
const link = (label, href, className) => {
  const node = text("a", label, className);
  node.href = href;
  return node;
};
const readable = (entry) => entry.descriptions[locale.value] || entry.descriptions.en || entry.description;
const languages = new Set(["en", "de"]);
const localeAtUrl = () => {
  const value = new URL(location.href).searchParams.get("lang");
  return languages.has(value) ? value : null;
};
function catalogUrl(id, language = locale.value) {
  const url = new URL(location.href);
  url.hash = "";
  if (id) url.searchParams.set("extension", id);
  else url.searchParams.delete("extension");
  if (language === "de") url.searchParams.set("lang", "de");
  else url.searchParams.delete("lang");
  return url;
}
locale.value = localeAtUrl() ?? "en";
if ("scrollRestoration" in history) history.scrollRestoration = "manual";

function detailsLink(entry, label, className) {
  const node = link(label, catalogUrl(entry.id), className);
  node.dataset.extension = entry.id;
  node.addEventListener("click", event => {
    if (event.button !== 0 || event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
    event.preventDefault();
    current.focusId = entry.id;
    current.scroll = window.scrollY;
    history.pushState({ fromCatalog: true }, "", catalogUrl(entry.id));
    syncDetail(true);
  });
  return node;
}

function renderShowcase() {
  const entry = current.extensions.find(p => p.id === "projects" && p.screenshots.length)
    ?? current.extensions.find(p => p.screenshots.length);
  if (!entry) return;
  const title = detailsLink(entry, "");
  const picture = text("img", "", "catalog-hero-picture");
  picture.alt = `${entry.name} workspace preview`;
  picture.src = entry.screenshots[0];
  const caption = text("div", "", "catalog-showcase-line");
  caption.append(text("span", "Inside a.cloud"), text("strong", `${entry.name} ↗`));
  picture.addEventListener("error", () => { showcase.hidden = true; }, { once: true });
  title.append(picture, caption);
  showcase.append(title);
  showcase.hidden = false;
}

function renderFilters() {
  renderPublicCategories(filters, current.categories, current.category, category => {
    current.category = category;
    renderEntries();
  });
}

function presentEntry(entry) {
  return {
    entry,
    category: categoryName(entry.category),
    description: readable(entry),
    language: entry.descriptions[locale.value] ? locale.value : "en",
  };
}

function renderEntries() {
  renderFilters();
  const tokens = normalized(query.value.trim()).split(/\s+/).filter(Boolean);
  const items = current.extensions.filter(entry => {
    const searchable = normalized([entry.id, entry.name, entry.author, categoryName(entry.category),
      entry.description, ...Object.values(entry.descriptions)].join(" "));
    return (current.category === "all" || current.category === entry.category)
      && tokens.every(term => searchable.includes(term));
  });
  const result = items.length;
  count.textContent = result === 0 ? "No extensions match. Try another term or choose All."
    : `${result} ${result === 1 ? "extension" : "extensions"}`;
  renderPublicCards(grid, items.map(entry => ({
    ...presentEntry(entry),
    href: catalogUrl(entry.id).href,
    onNavigate: event => {
      if (event.button !== 0 || event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
      event.preventDefault();
      current.focusId = entry.id;
      current.scroll = window.scrollY;
      history.pushState({ fromCatalog: true }, "", catalogUrl(entry.id));
      syncDetail(true);
    },
  })));
}

function backLink() {
  const node = link("← All extensions", catalogUrl(null), "product-back");
  node.addEventListener("click", event => {
    if (event.button !== 0 || event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
    event.preventDefault();
    goBack();
  });
  return node;
}

function goBack() {
  if (history.state?.fromCatalog) history.back();
  else {
    history.replaceState(null, "", catalogUrl(null));
    syncDetail(true);
  }
}

function releaseNotes(entry) {
  const section = text("section", "", "product-release");
  section.setAttribute("aria-labelledby", "product-release-title");
  const heading = text("h2", "Changelog");
  heading.id = "product-release-title";
  section.append(heading);
  const versions = entry.notes.filter(release => (release.entries?.[locale.value] || release.entries?.en)?.length);
  for (const release of versions) {
    const block = text("div", "", "product-note-item");
    const badge = text("strong", `Version ${release.version}`);
    block.append(badge);
    if (release.date) {
      const date = text("time", release.date);
      date.dateTime = release.date;
      block.append(date);
    }
    const notes = release.entries?.[locale.value] || release.entries.en;
    const list = text("ul", "", "catalog-notes");
    if (release.entries?.[locale.value] && locale.value !== "en") list.lang = locale.value;
    for (const note of notes) list.append(text("li", note));
    block.append(list);
    section.append(block);
  }
  if (!versions.length) section.append(text("p", "No notes were published for this registry version."));
  section.append(entry.notesUrl
    ? link("Full changelog on GitHub ↗︎", entry.notesUrl)
    : link("View the published registry entry ↗", current.registry));
  return section;
}

function technicalDetails(entry) {
  const section = text("section", "", "product-facts");
  section.setAttribute("aria-labelledby", "product-facts-title");
  const heading = text("h2", "App information");
  heading.id = "product-facts-title";
  const facts = text("dl");
  const row = (key, value) => facts.append(text("dt", key), text("dd", value));
  row("Published version", entry.version);
  row("Category", categoryName(entry.category));
  if (entry.author) row("Publisher", entry.author);
  row("Compatibility", "Self-hosted a.cloud");
  row("Installation", "Admin access required");
  section.append(heading, facts, text("p", "Check the App Store on your server for versions available on your instance."));
  const registry = text("div", "", "product-registry");
  registry.append(link("Signed registry and package metadata ↗", current.registry),
    link("Registry signature ↗", current.registry + ".sig"));
  section.append(registry);
  return section;
}

function showDetails(entry) {
  const breadcrumbs = text("div", "", "product-breadcrumbs");
  const language = text("label", "", "catalog-locale product-language");
  language.append(text("span", "Description language"));
  const select = locale.cloneNode(true);
  select.removeAttribute("id");
  select.value = locale.value;
  select.addEventListener("change", () => {
    locale.value = select.value;
    history.replaceState(history.state, "", catalogUrl(entry.id));
    renderEntries();
    renderPublicHero(hero, presentEntry(entry));
    detail.querySelector(".product-release").replaceWith(releaseNotes(entry));
  });
  language.append(select);
  breadcrumbs.append(backLink(), language);

  clearDetail();
  const hero = text("div", "", "product-hero-root");
  const extras = text("div", "", "product-extras");
  extras.append(releaseNotes(entry), technicalDetails(entry));
  detail.append(breadcrumbs, hero);
  renderPublicHero(hero, presentEntry(entry));
  if (entry.screenshots.length || entry.video) {
    const media = text("div", "", "product-media-root");
    detail.append(media);
    renderPublicGallery(media, entry);
  }
  detail.append(extras);
  document.title = `${entry.name} · a.cloud App Store`;
}

function clearDetail() {
  for (const node of detail.querySelectorAll(".product-hero-root,.product-media-root")) clearView(node);
  detail.replaceChildren();
}

function syncDetail(shouldFocus = false) {
  const id = new URL(location.href).searchParams.get("extension");
  const entry = current.extensions.find(candidate => candidate.id === id);
  const requestedLocale = localeAtUrl() ?? "en";
  if (entry && locale.value !== requestedLocale) {
    locale.value = requestedLocale;
    renderEntries();
  }
  if (!entry) {
    const existing = current.selected;
    detail.hidden = true;
    clearDetail();
    browse.hidden = false;
    current.selected = null;
    document.title = "App Store · a.cloud";
    if (id) count.textContent = "That extension is not in this published catalog.";
    else renderEntries();
    if (existing || shouldFocus) {
      history.replaceState(null, "", catalogUrl(null));
      window.scrollTo({ top: current.scroll, behavior: "instant" });
      const opener = [...grid.querySelectorAll("a[data-extension]")].find(node => node.dataset.extension === current.focusId);
      const target = opener ?? query;
      target.focus({ preventScroll: true });
    }
    return;
  }
  if (current.selected === id && !detail.hidden) return;
  current.selected = id;
  browse.hidden = true;
  showDetails(entry);
  detail.hidden = false;
  window.scrollTo({ top: 0, behavior: "instant" });
  if (shouldFocus) detail.querySelector("h1").focus({ preventScroll: true });
}

window.addEventListener("popstate", () => syncDetail(true));
query.addEventListener("input", renderEntries);
locale.addEventListener("change", () => {
  history.replaceState(history.state, "", catalogUrl(null));
  renderEntries();
});

fetch("data.json").then(response => {
  if (!response.ok) throw new Error(`catalog HTTP ${response.status}`);
  return response.json();
}).then(snapshot => {
  current.extensions = snapshot.extensions;
  current.registry = snapshot.registry;
  current.categories = ["all", ...new Set(snapshot.extensions.map(entry => entry.category))]
    .map(id => ({ id, label: categoryName(id) }))
    .sort((a, b) => a.id === "all" ? -1 : b.id === "all" ? 1 : a.label.localeCompare(b.label));
  document.querySelector("#registry-link").href = snapshot.registry;
  document.querySelector("#registry-link").textContent = `Official registry · ${snapshot.registryDate}`;
  document.querySelector("#plugins-link").href = snapshot.plugins;
  renderShowcase();
  renderEntries();
  syncDetail();
}).catch(() => {
  count.textContent = "The catalog could not be loaded. You can still browse the official registry on GitHub.";
});
