// Picking a tale in the turning graph, on the graph page and in the home page's hero. Click or
// tap a tale in the map, the tray or the walk, or press Enter or Space on it, and it becomes the
// picked tale: the map, the beads, the walk and the card beside it follow. Where the page asks
// for it (data-graph-address), the address gains #<slug>, and opening the page with such an
// address picks that tale. It also holds the turning graph still while a finger is on it.
//
// It reads /graph.json. If that fails, or does not match the page, it changes nothing: the page
// stays as it was built, complete without this script. Text from the data goes in as text, never
// as HTML; looks change through classes only.
(function () {
  var root = document.querySelector('[data-graph]');
  if (!root || !window.fetch || !window.history || !Element.prototype.closest) return;
  var map = root.querySelector('[data-orb="map"]');
  var walk = root.querySelector('[data-orb="walk"]');
  var address = root.hasAttribute('data-graph-address');
  if (!map) return;
  var orbs = walk ? [map, walk] : [map];

  var MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
  var MOST_AROUND = 12;
  var ID = /^t\d+$/;

  fetch(root.getAttribute('data-json'), { credentials: 'same-origin' })
    .then(function (response) {
      if (!response.ok) throw new Error('graph.json: ' + response.status);
      return response.json();
    })
    .then(function (data) {
      var nodes = read(data);
      if (nodes) start(nodes);
    })
    .catch(function () {
      // The page without this script is the whole page.
    });

  // The nodes by id, if the data is what this page was built from; otherwise nothing.
  function read(data) {
    if (!data || !Array.isArray(data.nodes)) return null;
    var nodes = {};
    var ids = function (list) {
      return Array.isArray(list) && list.every(function (id) { return typeof id === 'string' && ID.test(id); });
    };
    for (var i = 0; i < data.nodes.length; i++) {
      var n = data.nodes[i];
      if (!n || typeof n.id !== 'string' || !ID.test(n.id)) return null;
      if (typeof n.slug !== 'string' || typeof n.title !== 'string') return null;
      if (typeof n.href !== 'string' || n.href.charAt(0) !== '/' || n.href.charAt(1) === '/') return null;
      if (!ids(n.neighbours) || !ids(n.links_to) || !ids(n.linked_from)) return null;
      nodes[n.id] = n;
    }
    var named = root.querySelectorAll('[data-id]');
    for (var j = 0; j < named.length; j++) {
      if (!nodes[named[j].getAttribute('data-id')]) return null;
    }
    return nodes;
  }

  function start(nodes) {
    var bySlug = {};
    Object.keys(nodes).forEach(function (id) { bySlug[nodes[id].slug] = id; });
    var side = {
      title: root.querySelector('[data-g="title"]'),
      short: root.querySelector('[data-g="short"]'),
      desc: root.querySelector('[data-g="desc"]'),
      meta: root.querySelector('[data-g="meta"]'),
      read: root.querySelector('[data-g="read"]'),
      to: root.querySelector('[data-g="to"]'),
      from: root.querySelector('[data-g="from"]'),
      toBox: root.querySelector('[data-g="to-box"]'),
      fromBox: root.querySelector('[data-g="from-box"]'),
      alone: root.querySelector('[data-g="walk-alone"]'),
      more: root.querySelector('[data-g="walk-more"]'),
      moreCount: root.querySelector('[data-g="walk-more-n"]')
    };
    var beads = map.querySelector('[data-orb-beads]');
    var walkDisc = walk && walk.querySelector('[data-orb-walk]');
    // The tales that have a place on this map's disc: beads run only between them.
    var placed = {};
    map.querySelectorAll('.orb-n .vgn[data-id]').forEach(function (el) {
      placed[el.getAttribute('data-id')] = true;
    });
    var first = root.querySelector('.vgn.sel, .gt.sel');
    var picked = first ? first.getAttribute('data-id') : null;

    // The tales in the map and the walk become buttons that pick, reachable by keyboard in the
    // order "most linked first"; the tray's tales pick too.
    orbs.forEach(function (orb) {
      orb.removeAttribute('aria-hidden');
      orb.setAttribute('role', 'group');
      orb.setAttribute('aria-label', 'Pick a tale');
    });
    if (beads) beads.setAttribute('aria-hidden', 'true');
    root.querySelectorAll('[data-id]').forEach(asButton);

    root.addEventListener('click', function (event) {
      var tale = event.target.closest('[data-id]');
      if (!tale || !root.contains(tale)) return;
      event.preventDefault();
      pick(tale.getAttribute('data-id'), true);
    });
    root.addEventListener('keydown', function (event) {
      if (event.key !== ' ' && event.key !== 'Spacebar') return;
      var tale = event.target.closest && event.target.closest('[data-id]');
      if (!tale) return;
      event.preventDefault();
      pick(tale.getAttribute('data-id'), true);
    });

    // Hold the turn still while a finger (or a pressed pointer) is on the graph.
    orbs.forEach(function (orb) {
      var release = function () { orb.classList.remove('held'); };
      orb.addEventListener('pointerdown', function () { orb.classList.add('held'); });
      orb.addEventListener('pointerup', release);
      orb.addEventListener('pointercancel', release);
      orb.addEventListener('pointerleave', release);
    });

    if (address) {
      window.addEventListener('hashchange', fromAddress);
      fromAddress();
    }

    function fromAddress() {
      var slug = decodeURIComponent(location.hash.slice(1));
      if (slug && bySlug[slug] && bySlug[slug] !== picked) pick(bySlug[slug], false);
    }

    function asButton(el) {
      el.setAttribute('role', 'button');
      el.setAttribute('tabindex', '0');
      el.setAttribute('aria-pressed', el.getAttribute('data-id') === picked ? 'true' : 'false');
    }

    function pick(id, byHand) {
      var node = nodes[id];
      if (!node) return;
      var hadFocusInWalk = walk ? walk.contains(document.activeElement) : false;
      picked = id;
      var around = {};
      node.neighbours.forEach(function (n) { around[n] = true; });

      // The map: the picked tale, its neighbours, the rest quiet.
      map.querySelectorAll('.vgn[data-id]').forEach(function (el) {
        var at = el.getAttribute('data-id');
        el.classList.toggle('sel', at === id);
        el.classList.toggle('nb', at !== id && around[at] === true);
        el.classList.toggle('far', at !== id && around[at] !== true);
      });
      root.querySelectorAll('.gt[data-id]').forEach(function (el) {
        el.classList.toggle('sel', el.getAttribute('data-id') === id);
      });
      map.querySelectorAll('.ge').forEach(function (line) {
        line.classList.toggle('on', line.getAttribute('data-from') === id || line.getAttribute('data-to') === id);
      });

      // The beads run along the picked tale's links, the way each link points.
      if (beads) {
        clear(beads);
        var runs = node.linked_from.map(function (n) { return [n, id]; })
          .concat(node.links_to.map(function (n) { return [id, n]; }))
          .filter(function (run) { return placed[run[0]] && placed[run[1]]; });
        runs.forEach(function (run, i) {
          beads.appendChild(bead('f-' + run[0] + ' t-' + run[1] + ' sd' + (i % 5)));
        });
      }

      drawWalk(node);
      fillSide(node);
      root.querySelectorAll('[data-id]').forEach(function (el) {
        el.setAttribute('aria-pressed', el.getAttribute('data-id') === id ? 'true' : 'false');
      });

      // One ripple from the picked tale.
      root.querySelectorAll('.vgn.sel').forEach(function (el) {
        el.classList.remove('rip');
        void el.offsetWidth;
        el.classList.add('rip');
      });

      if (byHand && address) history.replaceState(null, '', '#' + encodeURIComponent(node.slug));
      if (hadFocusInWalk) {
        var middle = walk.querySelector('.orb-c [data-id]');
        if (middle) middle.focus();
      }
    }

    // The walk: the picked tale in the middle, up to twelve neighbours round it.
    function drawWalk(node) {
      if (!walkDisc) return;
      clear(walkDisc);
      var around = node.neighbours.slice(0, MOST_AROUND);
      var k = around.length;
      var from = {};
      var to = {};
      node.linked_from.forEach(function (n) { from[n] = true; });
      node.links_to.forEach(function (n) { to[n] = true; });
      around.forEach(function (n, i) {
        walkDisc.appendChild(make('i', 'orb-spoke wk' + k + '-' + (i + 1)));
      });
      around.forEach(function (n, i) {
        var place = ' wk' + k + '-' + (i + 1);
        if (from[n]) walkDisc.appendChild(bead('in' + place + ' sd' + (i % 5)));
        if (to[n]) walkDisc.appendChild(bead('out' + place + ' sd' + ((i + 2) % 5)));
      });
      walkDisc.appendChild(tale(node, 'orb-n orb-c', 'sel'));
      around.forEach(function (n, i) {
        walkDisc.appendChild(tale(nodes[n], 'orb-n orb-wn wk' + k + '-' + (i + 1), 'nb'));
      });
      if (side.alone) side.alone.hidden = k > 0;
      if (side.more) {
        side.more.hidden = node.neighbours.length <= MOST_AROUND;
        if (side.moreCount) side.moreCount.textContent = String(node.neighbours.length - MOST_AROUND);
      }
    }

    function tale(node, outer, state) {
      var a = make('a', 'vgn col ' + state);
      a.href = node.href;
      a.setAttribute('data-id', node.id);
      asButton(a);
      a.appendChild(make('i', 'vgd d' + Math.min(node.links || 0, 3)));
      var label = make('span', 'vgl');
      label.textContent = short(node.title);
      a.appendChild(label);
      var u = make('span', 'orb-u');
      u.appendChild(a);
      var n = make('span', outer);
      n.appendChild(u);
      return n;
    }

    function bead(classes) {
      var spark = make('span', 'orb-u');
      spark.appendChild(make('i', 'orb-spark'));
      var n = make('span', 'orb-n orb-s ' + classes);
      n.appendChild(spark);
      return n;
    }

    // The side card: the picked tale, then its links each way.
    function fillSide(node) {
      if (side.title) side.title.textContent = node.title;
      if (side.short) side.short.textContent = short(node.title);
      if (side.desc) side.desc.textContent = typeof node.description === 'string' ? node.description : '';
      if (side.meta) side.meta.textContent = meta(node);
      if (side.read) side.read.href = node.href;
      list(side.to, side.toBox, node.links_to, '→');
      list(side.from, side.fromBox, node.linked_from, '←');
    }

    function list(box, section, ids, arrow) {
      if (!box) return;
      clear(box);
      ids.forEach(function (id) {
        var n = nodes[id];
        var a = make('a', 'gside-row tale-link');
        a.href = n.href;
        var mark = make('span', 'gside-arrow');
        mark.setAttribute('aria-hidden', 'true');
        mark.textContent = arrow;
        var title = make('span', 'tt');
        title.textContent = short(n.title);
        a.appendChild(mark);
        a.appendChild(title);
        box.appendChild(a);
      });
      if (section) section.hidden = ids.length === 0;
    }
  }

  // "9 Apr 2026 · Tim, agent · 3 min read", as the page writes it.
  function meta(node) {
    var parts = [day(node.date)];
    var who = node.author;
    if (who && typeof who.name === 'string') {
      parts.push(typeof who.kind === 'string' ? who.name + ', ' + who.kind : who.name);
    }
    parts.push(node.withdrawn === true ? 'Withdrawn' : (Number(node.minutes) || 0) + ' min read');
    return parts.join(' · ');
  }

  function day(iso) {
    var m = /^(\d{4})-(\d{2})-(\d{2})/.exec(String(iso || ''));
    return m ? Number(m[3]) + ' ' + MONTHS[Number(m[2]) - 1] + ' ' + m[1] : '';
  }

  // A title up to its first colon, as the page's labels show it.
  function short(title) {
    var at = title.indexOf(':');
    var head = at >= 0 ? title.slice(0, at).trim() : '';
    return head ? head : title;
  }

  function make(tag, classes) {
    var el = document.createElement(tag);
    el.className = classes;
    return el;
  }

  function clear(el) {
    while (el.firstChild) el.removeChild(el.firstChild);
  }
})();
