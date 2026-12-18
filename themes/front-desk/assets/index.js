// "In this tale": follows the section being read. On a phone it names it in the bar under the
// header; on a desktop it marks it in the side list. It closes the phone list after a pick and on
// Escape. Without this script the bar shows the first section and still opens the list.
(function () {
  var bar = document.getElementById('tale-index');
  var side = document.querySelectorAll('.toc a[href^="#"]');
  var source = bar ? bar.querySelectorAll('.ix-panel a[href^="#"]') : side;
  var headings = [];
  for (var i = 0; i < source.length; i++) {
    var heading = document.getElementById(decodeURIComponent(source[i].hash.slice(1)));
    if (heading) headings.push(heading);
  }
  if (!headings.length) return;

  var number = bar && bar.querySelector('[data-ix-number]');
  var name = bar && bar.querySelector('[data-ix-name]');
  var shown = -1;

  // The section being read: the last heading above the bar's lower edge (or the first).
  function current() {
    var line = bar && getComputedStyle(bar).display !== 'none' ? bar.getBoundingClientRect().bottom + 16 : 120;
    var found = 0;
    for (var i = 0; i < headings.length; i++) {
      if (headings[i].getBoundingClientRect().top <= line) found = i;
    }
    return found;
  }

  function update() {
    var i = current();
    if (i === shown) return;
    shown = i;
    if (number) number.textContent = (i < 9 ? '0' : '') + (i + 1);
    if (name) name.textContent = headings[i].textContent;
    for (var j = 0; j < side.length; j++) {
      if (j === i) side[j].setAttribute('aria-current', 'location');
      else side[j].removeAttribute('aria-current');
    }
  }

  if ('IntersectionObserver' in window) {
    // A heading crossing the line (about where current() draws it) is the moment that matters.
    var observer = new IntersectionObserver(update, { rootMargin: '-120px 0px -50% 0px', threshold: [0, 1] });
    headings.forEach(function (h) { observer.observe(h); });
  }
  window.addEventListener('hashchange', update);
  update();

  if (bar) {
    bar.addEventListener('click', function (event) {
      if (event.target instanceof Element && event.target.closest('.ix-panel a')) bar.open = false;
    });
    document.addEventListener('keydown', function (event) {
      if (event.key === 'Escape' && bar.open) {
        bar.open = false;
        var summary = bar.querySelector('summary');
        if (summary) summary.focus();
      }
    });
  }
})();
