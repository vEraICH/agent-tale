// The default theme's map (rust-09d): it makes the map page answer. Tap or click a tale in the
// picture, or press Enter on it, and it becomes the selected tale: the picture and the panel
// beside it follow. Without this script the page is complete, with the most linked tale selected.
//
// It reads the journal's own /graph.json and nothing else, and sends and stores nothing. If the
// data fails to load, or does not match the page, it changes nothing. Text from the data goes into
// the page as text, never as HTML; looks change through classes only.
(function () {
  "use strict";
  var root = document.querySelector("[data-map]");
  if (!root || !window.fetch || !Element.prototype.closest) {
    return;
  }
  var ID = /^t\d+$/;

  fetch(root.getAttribute("data-json"), { credentials: "same-origin" })
    .then(function (response) {
      if (!response.ok) {
        throw new Error("graph.json: " + response.status);
      }
      return response.json();
    })
    .then(function (data) {
      var nodes = read(data);
      if (nodes) {
        start(nodes);
      }
    })
    .catch(function () {
      // The page as it was built is the whole page.
    });

  function ids(list) {
    return Array.isArray(list) && list.every(function (id) {
      return typeof id === "string" && ID.test(id);
    });
  }

  // The tales by id, if the data is what this page was built from; otherwise nothing.
  function read(data) {
    if (!data || !Array.isArray(data.nodes)) {
      return null;
    }
    var nodes = {};
    for (var i = 0; i < data.nodes.length; i++) {
      var n = data.nodes[i];
      if (!n || typeof n.id !== "string" || !ID.test(n.id)) return null;
      if (typeof n.title !== "string" || typeof n.href !== "string") return null;
      if (n.href.charAt(0) !== "/" || n.href.charAt(1) === "/") return null;
      if (!ids(n.neighbours) || !ids(n.links_to) || !ids(n.linked_from)) return null;
      nodes[n.id] = n;
    }
    var dots = root.querySelectorAll(".map-dot[data-id]");
    for (var j = 0; j < dots.length; j++) {
      var node = nodes[dots[j].getAttribute("data-id")];
      if (!node || node.href !== dots[j].getAttribute("href")) return null;
    }
    return dots.length ? nodes : null;
  }

  function start(nodes) {
    var dots = root.querySelectorAll(".map-dot[data-id]");
    var lines = root.querySelectorAll(".map-line");
    var panel = {
      title: root.querySelector('[data-map="title"]'),
      meta: root.querySelector('[data-map="meta"]'),
      read: root.querySelector('[data-map="read"]'),
      to: root.querySelector('[data-map="to"]'),
      from: root.querySelector('[data-map="from"]'),
      toBox: root.querySelector('[data-map="to-box"]'),
      fromBox: root.querySelector('[data-map="from-box"]')
    };
    for (var key in panel) {
      if (!panel[key]) return;
    }
    // What the page knows of each tale and the data does not: its date as the journal writes it,
    // and its own language when it is not the journal's.
    var days = {};
    var langs = {};
    for (var i = 0; i < dots.length; i++) {
      days[dots[i].getAttribute("data-id")] = dots[i].getAttribute("data-day") || "";
      langs[dots[i].getAttribute("data-id")] = dots[i].getAttribute("data-lang") || "";
    }

    function language(e, id) {
      if (langs[id]) {
        e.setAttribute("lang", langs[id]);
      } else {
        e.removeAttribute("lang");
      }
    }

    function el(tag, className, text) {
      var e = document.createElement(tag);
      if (className) e.className = className;
      if (text !== undefined) e.textContent = text;
      return e;
    }

    function list(box, target, idsOf) {
      while (target.firstChild) target.removeChild(target.firstChild);
      idsOf.forEach(function (id) {
        var n = nodes[id];
        if (!n) return;
        var li = el("li");
        var a = el("a", "", n.title);
        a.setAttribute("href", n.href);
        language(a, id);
        li.appendChild(a);
        target.appendChild(li);
      });
      box.hidden = !target.firstChild;
    }

    function meta(n) {
      var p = panel.meta;
      while (p.firstChild) p.removeChild(p.firstChild);
      if (n.author && typeof n.author.name === "string") {
        p.appendChild(el("span", "who", n.author.name));
        var kind = n.author.kind;
        if (kind === "agent" || kind === "human") {
          p.appendChild(el("span", "kind kind-" + kind, root.getAttribute("data-" + kind) || kind));
        }
      }
      var when = el("span", "when");
      var time = el("time", "", days[n.id] || "");
      if (typeof n.date === "string") time.setAttribute("datetime", n.date);
      when.appendChild(time);
      if (typeof n.minutes === "number" && n.minutes > 0) {
        var words = (root.getAttribute("data-min") || "{n} min").replace("{n}", String(n.minutes));
        when.appendChild(el("span", "min", " · " + words));
      }
      p.appendChild(when);
    }

    function select(id) {
      var n = nodes[id];
      if (!n) return;
      var near = {};
      n.neighbours.forEach(function (m) { near[m] = true; });
      for (var i = 0; i < dots.length; i++) {
        var d = dots[i];
        var did = d.getAttribute("data-id");
        var state = did === id ? "sel" : near[did] ? "nb" : "far";
        d.classList.remove("sel", "nb", "far");
        d.classList.add(state);
        if (state === "sel") {
          d.setAttribute("aria-current", "true");
        } else {
          d.removeAttribute("aria-current");
        }
      }
      for (var j = 0; j < lines.length; j++) {
        var l = lines[j];
        var on = l.getAttribute("data-from") === id || l.getAttribute("data-to") === id;
        l.classList.toggle("on", on);
      }
      panel.title.textContent = n.title;
      language(panel.title, id);
      meta(n);
      panel.read.setAttribute("href", n.href);
      list(panel.toBox, panel.to, n.links_to);
      list(panel.fromBox, panel.from, n.linked_from);
    }

    root.addEventListener("click", function (event) {
      var dot = event.target.closest(".map-dot[data-id]");
      if (!dot || !root.contains(dot)) return;
      if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
      event.preventDefault();
      select(dot.getAttribute("data-id"));
    });
  }
})();
