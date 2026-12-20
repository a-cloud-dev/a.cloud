"use strict";

const grid = document.querySelector("#catalog-grid");
const filters = document.querySelector("#categories");
const count = document.querySelector("#result-count");
const query = document.querySelector("#query");
const locale = document.querySelector("#locale");
const dialog = document.querySelector("#extension");
const detail = document.querySelector("#extension-body");
const showcase = document.querySelector("#showcase");
const current = { extensions: [], category: "all", selected: null };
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
const detailUrl = (id) => {
  const url = new URL(location.href);
  url.searchParams.set("extension", id);
  return url;
};

function logo(entry) {
  const wrapper = text("span", "", "catalog-logo");
  wrapper.setAttribute("aria-hidden", "true");
  const fallback = () => { wrapper.textContent = entry.name.split(/\s+/).slice(0, 2).map(s => s[0]).join(""); };
  if (!entry.icon) {
    fallback();
  } else {
    const img = text("img", "");
    img.alt = "";
    img.loading = "lazy";
    img.addEventListener("error", fallback, { once: true });
    img.src = entry.icon;
    wrapper.append(img);
  }
  return wrapper;
}

function detailsLink(entry, label, className) {
  const node = link(label, detailUrl(entry.id), className);
  node.addEventListener("click", event => {
    if (event.button !== 0 || event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
    event.preventDefault();
    history.pushState({ fromCatalog: true }, "", node.href);
    syncDetail();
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
  const categories = [...new Set(current.extensions.map(p => p.category))]
    .sort((a, b) => categoryName(a).localeCompare(categoryName(b)));
  for (const id of ["all", ...categories]) {
    const button = text("button", categoryName(id));
    button.type = "button";
    button.dataset.category = id;
    button.addEventListener("click", () => {
      current.category = id;
      renderEntries();
    });
    filters.append(button);
  }
}

function renderEntries() {
  for (const button of filters.querySelectorAll("button")) {
    button.setAttribute("aria-pressed", String(button.dataset.category === current.category));
  }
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
  const fragment = document.createDocumentFragment();
  for (const entry of items) {
    const li = text("li");
    const article = text("article", "", "catalog-card");
    const heading = text("div", "", "catalog-card-heading");
    const name = text("div");
    name.append(text("h3", entry.name), text("small", `Registry v${entry.version}`));
    heading.append(logo(entry), name);
    const footer = text("div", "", "catalog-card-footer");
    const action = detailsLink(entry, "View details");
    action.setAttribute("aria-label", `View details for ${entry.name}`);
    footer.append(text("span", categoryName(entry.category)), action);
    const description = text("p", readable(entry));
    if (locale.value !== "en" && entry.descriptions[locale.value]) description.lang = locale.value;
    article.append(heading, description, footer);
    li.append(article);
    fragment.append(li);
  }
  grid.replaceChildren(fragment);
}

function showDetails(entry) {
  const header = text("div", "", "catalog-detail-head");
  const title = text("div");
  const heading = text("h2", entry.name);
  heading.id = "extension-title";
  title.append(heading, text("p", `${categoryName(entry.category)} · Published registry version ${entry.version}`));
  header.append(logo(entry), title);
  const paragraph = text("p", readable(entry));
  if (locale.value !== "en" && entry.descriptions[locale.value]) paragraph.lang = locale.value;
  const links = text("div", "", "catalog-detail-links");
  links.append(link("Open on GitHub ↗", entry.docsUrl, "btn"), link("Installation guide ↗", "../docs.html#extensions", "btn"));
  detail.replaceChildren(header, paragraph, links);
  if (entry.screenshots.length || entry.video) {
    const media = text("section");
    media.append(text("h3", "Preview"));
    if (entry.previewFromSource) {
      media.append(text("p", "These previews are from the plugin source and may show changes newer than the signed registry version.", "catalog-preview-note"));
    }
    const gallery = text("div", "", "catalog-gallery");
    for (const [index, src] of entry.screenshots.entries()) {
      const screenshot = text("img");
      screenshot.alt = `${entry.name}, screenshot ${index + 1}`;
      screenshot.loading = "lazy";
      screenshot.src = src;
      gallery.append(link("", src));
      gallery.lastChild.append(screenshot);
    }
    media.append(gallery);
    if (entry.video) {
      const videoHead = text("h3", "Demo");
      const video = text("video");
      video.controls = true;
      video.playsInline = true;
      video.preload = "none";
      video.setAttribute("aria-label", `${entry.name} demo`);
      if (entry.screenshots[0]) video.poster = entry.screenshots[0];
      video.src = entry.video;
      video.append(link("Open the demo video", entry.video));
      media.append(videoHead, video, text("p", "Screen recording of the extension in use.", "catalog-preview-note"));
    }
    detail.append(media);
  } else {
    detail.append(text("p", "No preview has been published for this extension.", "catalog-missing"));
  }
  const changes = text("section");
  changes.append(text("h3", "Changelog"));
  if (!entry.notes.length) {
    changes.append(text("p", "No inline notes were published for this registry version.", "catalog-missing"));
  }
  for (const release of entry.notes) {
    changes.append(text("strong", `v${release.version}${release.date ? " · " + release.date : ""}`));
    const list = text("ul", "", "catalog-notes");
    const notes = release.entries?.[locale.value] || release.entries?.en || [];
    for (const note of notes) list.append(text("li", note));
    if (list.childElementCount) changes.append(list);
  }
  if (entry.notesUrl) changes.append(link("Full changelog on GitHub ↗", entry.notesUrl));
  else changes.append(link("Read the registry entry ↗", entry.docsUrl));
  detail.append(changes);
}

function syncDetail() {
  const id = new URL(location.href).searchParams.get("extension");
  const entry = current.extensions.find(candidate => candidate.id === id);
  if (!entry) {
    if (dialog.open) dialog.close();
    if (id) count.textContent = "That extension is not in this published catalog.";
    current.selected = null;
    return;
  }
  if (current.selected === id && dialog.open) return;
  current.selected = id;
  showDetails(entry);
  dialog.showModal();
  dialog.scrollTop = 0;
}

dialog.addEventListener("close", () => {
  current.selected = null;
  detail.replaceChildren();
  const url = new URL(location.href);
  if (!url.searchParams.has("extension")) return;
  if (history.state?.fromCatalog) history.back();
  else {
    url.searchParams.delete("extension");
    history.replaceState(null, "", url);
  }
});
window.addEventListener("popstate", syncDetail);
query.addEventListener("input", renderEntries);
locale.addEventListener("change", renderEntries);

fetch("data.json").then(response => {
  if (!response.ok) throw new Error(`catalog HTTP ${response.status}`);
  return response.json();
}).then(snapshot => {
  current.extensions = snapshot.extensions;
  document.querySelector("#registry-link").href = snapshot.registry;
  document.querySelector("#registry-link").textContent = `Official registry · ${snapshot.registryDate}`;
  document.querySelector("#plugins-link").href = snapshot.plugins;
  renderShowcase();
  renderFilters();
  renderEntries();
  syncDetail();
}).catch(() => {
  count.textContent = "The catalog could not be loaded. You can still browse the official registry on GitHub.";
});
