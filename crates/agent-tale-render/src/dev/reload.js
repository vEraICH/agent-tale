// agent-tale dev: reload the page after a good rebuild, and show the journal's problems at the
// bottom of the page while there are any. Served by `agent-tale dev` only; never part of a site.
(function () {
  var seen = null;
  var panel = null;
  var onProblemsPage = document.body && document.body.hasAttribute('data-dev-problems');

  function stylesheet() {
    if (document.getElementById('agent-tale-dev-css')) return;
    var link = document.createElement('link');
    link.id = 'agent-tale-dev-css';
    link.rel = 'stylesheet';
    link.href = '/__dev/dev.css';
    document.head.appendChild(link);
  }

  function show(problems) {
    if (onProblemsPage) return;
    if (!problems.length) {
      if (panel) {
        panel.parentNode.removeChild(panel);
        panel = null;
      }
      return;
    }
    stylesheet();
    if (!panel) {
      panel = document.createElement('section');
      panel.className = 'agent-tale-dev-problems';
      panel.setAttribute('role', 'status');
      document.body.appendChild(panel);
    }
    while (panel.firstChild) panel.removeChild(panel.firstChild);
    var title = document.createElement('strong');
    title.textContent = 'agent-tale dev: the journal has problems. This is the last good build.';
    panel.appendChild(title);
    problems.forEach(function (problem) {
      var line = document.createElement('pre');
      line.textContent = problem;
      panel.appendChild(line);
    });
  }

  function poll() {
    fetch('/__dev/state', { cache: 'no-store' })
      .then(function (response) { return response.json(); })
      .then(function (state) {
        if (seen === null) {
          seen = state.number;
        } else if (state.number !== seen) {
          location.reload();
          return;
        }
        show(Array.isArray(state.problems) ? state.problems : []);
      })
      .catch(function () {})
      .then(function () { setTimeout(poll, 1000); });
  }

  poll();
})();
