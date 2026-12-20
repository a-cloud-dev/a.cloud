"use strict";

const grid = document.querySelector("#catalog-grid");
const filters = document.querySelector("#categories");
const count = document.querySelector("#result-count");
const query = document.querySelector("#query");
const locale = document.querySelector("#locale");
const browse = document.querySelector("#catalog-browse");
const detail = document.querySelector("#extension-body");
const showcase = document.querySelector("#showcase");
const current = { extensions: [], category: "all", selected: null, focusId: null, scroll: 0, registry: "" };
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


const arrow = (direction) => direction === "prev" ? "←" : "→";
const button = (label, className) => {
  const node = text("button", label, className);
  node.type = "button";
  return node;
};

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

function gallery(entry) {
  const items = entry.screenshots.map((url, index) => ({ url, name: `Screenshot ${index + 1}`, type: "image" }));
  if (entry.video) items.push({ url: entry.video, name: "Demo video", type: "video" });
  if (!items.length) return null;
  const section = text("section", "", "product-media");
  section.setAttribute("aria-labelledby", "product-media-title");
  const heading = text("div", "", "product-section-heading");
  const title = text("h2", "Take a look");
  title.id = "product-media-title";
  const fullImage = link("Full-size image", "#", "product-full-image");
  fullImage.hidden = true;
  fullImage.target = "_blank";
  fullImage.rel = "noopener";
  fullImage.setAttribute("aria-label", "Full-size image (opens in a new tab)");
  heading.append(title, fullImage);

  const frame = text("div", "", "product-frame");
  frame.setAttribute("role", "region");
  frame.setAttribute("aria-label", `${entry.name} gallery`);
  frame.tabIndex = 0;
  const tray = text("div", "", "product-tray");
  const thumbs = text("div", "", "product-thumbs");
  thumbs.setAttribute("role", "group");
  thumbs.setAttribute("aria-label", "Choose a preview");
  const status = text("p", "", "product-position");
  status.setAttribute("role", "status");
  const nav = text("div", "", "product-gallery-nav");
  const prev = button(arrow("prev"), "product-arrow");
  const next = button(arrow("next"), "product-arrow");
  prev.setAttribute("aria-label", "Previous preview");
  next.setAttribute("aria-label", "Next preview");
  nav.append(prev, status, next);
  tray.append(thumbs, nav);
  if (items.length > 1) section.append(heading, frame, tray);
  else section.append(heading, frame, status);
  if (entry.previewFromSource) {
    section.append(text("p", "Preview from the public source; it may differ from the registry release.", "product-media-note"));
  }

  let selected = 0;
  let swipe;
  function paint(index) {
    selected = (index + items.length) % items.length;
    const item = items[selected];
    fullImage.hidden = item.type !== "image";
    if (!fullImage.hidden) fullImage.href = item.url;
    const player = frame.querySelector("video");
    if (player) player.pause();
    frame.replaceChildren();
    if (item.type === "video") {
      const video = text("video");
      video.controls = true;
      video.playsInline = true;
      video.preload = "metadata";
      video.setAttribute("aria-label", `${entry.name} demo`);
      if (entry.screenshots[0]) video.poster = entry.screenshots[0];
      video.src = item.url;
      video.addEventListener("error", () => {
        frame.replaceChildren(link("Open the demo video", item.url, "btn"));
      }, { once: true });
      frame.append(video);
    } else {
      const image = text("img");
      image.alt = `${entry.name} · ${item.name}`;
      image.draggable = false;
      image.decoding = "async";
      image.addEventListener("error", () => {
        frame.replaceChildren(text("p", "This preview could not be loaded."));
      }, { once: true });
      image.src = item.url;
      frame.append(image);
    }
    status.textContent = items.length > 1 ? `${selected + 1} / ${items.length}` : item.name;
    status.setAttribute("aria-label", `${item.name}, ${selected + 1} of ${items.length}`);
    [...thumbs.children].forEach((thumb, i) => thumb.setAttribute("aria-pressed", String(i === selected)));
  }

  for (const [i, item] of items.entries()) {
    const thumb = button("", "product-thumb");
    thumb.setAttribute("aria-label", item.name);
    if (item.type === "image") {
      const img = text("img");
      img.alt = "";
      img.src = item.url;
      img.loading = "lazy";
      thumb.append(img);
    } else {
      const play = text("span", "", "product-play");
      play.setAttribute("aria-hidden", "true");
      thumb.append(play, text("span", "Demo", "product-play-label"));
    }
    thumb.addEventListener("click", () => paint(i));
    thumbs.append(thumb);
  }
  prev.addEventListener("click", () => paint(selected - 1));
  next.addEventListener("click", () => paint(selected + 1));
  section.addEventListener("keydown", event => {
    if (items.length < 2 || event.target.closest("video") || !["ArrowLeft", "ArrowRight"].includes(event.key)) return;
    if (!frame.contains(event.target) && !tray.contains(event.target)) return;
    event.preventDefault();
    paint(selected + (event.key === "ArrowRight" ? 1 : -1));
    if (thumbs.contains(event.target)) thumbs.children[selected].focus();
  });
  frame.addEventListener("pointerdown", event => {
    if ((event.pointerType === "touch" || event.pointerType === "pen") && !event.target.closest("video")) {
      swipe = { x: event.clientX, y: event.clientY, id: event.pointerId };
    }
  });
  frame.addEventListener("pointerup", event => {
    if (!swipe || event.pointerId !== swipe.id) return;
    const dx = event.clientX - swipe.x;
    const dy = event.clientY - swipe.y;
    swipe = null;
    if (items.length > 1 && Math.abs(dx) >= 45 && Math.abs(dx) > Math.abs(dy) * 1.4) {
      paint(selected + (dx < 0 ? 1 : -1));
    }
  });
  frame.addEventListener("pointercancel", () => { swipe = null; });
  paint(0);
  return section;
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
    const pitch = detail.querySelector(".product-pitch");
    pitch.textContent = readable(entry);
    pitch.lang = entry.descriptions[locale.value] ? locale.value : "en";
    detail.querySelector(".product-release").replaceWith(releaseNotes(entry));
  });
  language.append(select);
  breadcrumbs.append(backLink(), language);

  const header = text("header", "", "product-hero");
  const identity = text("div", "", "product-identity");
  const title = text("div", "", "product-title");
  const eyebrow = text("p", categoryName(entry.category), "catalog-kicker");
  const heading = text("h1", entry.name);
  heading.id = "extension-title";
  heading.tabIndex = -1;
  const pitch = text("p", readable(entry), "product-pitch");
  pitch.lang = entry.descriptions[locale.value] ? locale.value : "en";
  title.append(eyebrow, heading, pitch);
  identity.append(logo(entry), title);
  const actions = text("div", "", "product-actions");
  actions.append(link("Installation guide ↗", "../docs.html#extensions", "btn main"),
    link("View on GitHub ↗", entry.docsUrl, "btn"));
  header.append(identity, actions);

  const extras = text("div", "", "product-extras");
  extras.append(releaseNotes(entry), technicalDetails(entry));
  detail.replaceChildren(breadcrumbs, header);
  const media = gallery(entry);
  if (media) detail.append(media);
  detail.append(extras);
  document.title = `${entry.name} · a.cloud App Store`;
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
    detail.replaceChildren();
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
