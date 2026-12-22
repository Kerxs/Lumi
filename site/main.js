// Lumi 课光 website: entrance and scroll animations, and the latest release links.
// No third-party scripts. The only request is GitHub's public releases API (no token).
(function () {
  "use strict";
  document.documentElement.classList.remove("no-js");

  var REPO = "Kerxs/Lumi";
  var reduce = window.matchMedia("(prefers-reduced-motion: reduce)").matches;

  // ---------- reveal on scroll ----------
  // Parts of a block (columns, pictures, phones, download rows, log lines, questions) get an index
  // so CSS can bring them in one after another.
  document.querySelectorAll(".cols3, .pair, .phones, .files, .tuts, .plats, .faq > div").forEach(function (group) {
    group.classList.add("stagger");
    Array.prototype.forEach.call(group.children, function (el, i) { el.style.setProperty("--i", i); });
  });
  document.querySelectorAll(".log li").forEach(function (el, i) { el.style.setProperty("--i", i); });

  var items = document.querySelectorAll(".reveal");
  var hasIO = "IntersectionObserver" in window;
  if (reduce || !hasIO) {
    items.forEach(function (el) { el.classList.add("in"); });
  } else {
    var io = new IntersectionObserver(function (entries) {
      entries.forEach(function (e) {
        if (e.isIntersecting) {
          e.target.classList.add("in");
          io.unobserve(e.target);
        }
      });
    }, { rootMargin: "0px 0px -12% 0px" });
    items.forEach(function (el) { io.observe(el); });

    // the log's "正在运行" dot breathes only while the log is on screen
    var log = document.querySelector(".log");
    if (log) {
      new IntersectionObserver(function (entries) {
        entries.forEach(function (e) { log.classList.toggle("onscreen", e.isIntersecting); });
      }).observe(log);
    }
  }

  // ---------- nav: shadow after scrolling, the section on screen is marked ----------
  var nav = document.querySelector(".nav");
  var links = {};
  document.querySelectorAll(".links a[href^='#']").forEach(function (a) { links[a.getAttribute("href").slice(1)] = a; });
  if (hasIO) {
    var seen = {};
    var spy = new IntersectionObserver(function (entries) {
      entries.forEach(function (e) { seen[e.target.id] = e.isIntersecting ? e.intersectionRatio : 0; });
      var best = null;
      Object.keys(seen).forEach(function (id) { if (seen[id] > 0 && (best === null || seen[id] > seen[best])) best = id; });
      Object.keys(links).forEach(function (id) { links[id].classList.toggle("on", id === best); });
    }, { rootMargin: "-30% 0px -50% 0px", threshold: [0, 0.25, 0.5, 1] });
    Object.keys(links).forEach(function (id) {
      var sec = document.getElementById(id);
      if (sec) spy.observe(sec);
    });
  }

  // ---------- scroll: nav shadow and a little parallax on the hero screenshot ----------
  var shot = document.querySelector(".stage .frame img");
  var ticking = false;
  function onScroll() {
    ticking = false;
    var y = window.scrollY || window.pageYOffset;
    if (nav) nav.classList.toggle("scrolled", y > 8);
    if (shot && !reduce && y < window.innerHeight * 1.5) shot.style.setProperty("--parallax", (-y * 0.06).toFixed(1) + "px");
  }
  window.addEventListener("scroll", function () {
    if (!ticking) { ticking = true; window.requestAnimationFrame(onScroll); }
  }, { passive: true });
  onScroll();

  // ---------- questions open and close smoothly ----------
  document.querySelectorAll("details").forEach(function (d) {
    var summary = d.querySelector("summary");
    var body = d.querySelector("p");
    if (!summary || !body || reduce || !body.animate) return;
    summary.addEventListener("click", function (ev) {
      ev.preventDefault();
      if (d.dataset.busy) return;
      d.dataset.busy = "1";
      var opening = !d.open;
      if (opening) d.open = true;
      var h = body.scrollHeight;
      var anim = body.animate(
        opening
          ? [{ height: "0px", opacity: 0, marginTop: "0px" }, { height: h + "px", opacity: 1, marginTop: "10px" }]
          : [{ height: h + "px", opacity: 1, marginTop: "10px" }, { height: "0px", opacity: 0, marginTop: "0px" }],
        { duration: 280, easing: "cubic-bezier(0.2, 0.7, 0.2, 1)" }
      );
      body.style.overflow = "hidden";
      anim.onfinish = function () {
        if (!opening) d.open = false;
        body.style.overflow = "";
        delete d.dataset.busy;
      };
    });
  });

  // ---------- latest release ----------
  var PATTERNS = {
    setup: /setup.*\.exe$/i,
    linux: /linux.*\.tar\.xz$/i,
    apk: /\.apk$/i
  };
  function mb(bytes) { return (bytes / 1048576).toFixed(1) + " MB"; }

  fetch("https://api.github.com/repos/" + REPO + "/releases/latest", { headers: { Accept: "application/vnd.github+json" } })
    .then(function (r) { if (!r.ok) throw new Error(r.status); return r.json(); })
    .then(function (rel) {
      var tag = rel.tag_name || "";
      document.querySelectorAll("[data-tag]").forEach(function (el) { el.textContent = tag; });
      if (rel.published_at) {
        var d = new Date(rel.published_at);
        document.querySelectorAll("[data-date]").forEach(function (el) {
          el.textContent = "，" + d.getFullYear() + " 年 " + (d.getMonth() + 1) + " 月 " + d.getDate() + " 日发布";
        });
      }
      var assets = rel.assets || [];
      document.querySelectorAll("[data-asset]").forEach(function (card) {
        var re = PATTERNS[card.getAttribute("data-asset")];
        var a = assets.filter(function (x) { return re.test(x.name); })[0];
        if (!a) return;           // keep the link to the release page
        var url = a.browser_download_url || "";
        if (url.indexOf("https://github.com/" + REPO + "/releases/download/") !== 0) return;
        card.href = url;
        var size = card.querySelector("[data-size]");
        if (size) size.textContent = mb(a.size);
        card.title = a.name;
      });
    })
    .catch(function () { /* offline or rate-limited: the cards keep linking to the release page */ });
})();
