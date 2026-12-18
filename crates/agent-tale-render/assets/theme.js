// Day and night. Loaded in the head, before the page is painted, so there is no flash.
// The reader's pick is kept in localStorage('theme'); with no pick, the system decides.
// With no script at all, the CSS follows the system and the button stays hidden.
(function () {
  var html = document.documentElement;
  var saved = null;
  try {
    saved = localStorage.getItem('theme');
  } catch (e) {
    /* private mode: no pick to read */
  }
  var dark = window.matchMedia && window.matchMedia('(prefers-color-scheme: dark)').matches;
  html.setAttribute('data-theme', saved === 'light' || saved === 'dark' ? saved : dark ? 'dark' : 'light');
  html.classList.add('js');

  function sync() {
    var button = document.getElementById('theme-toggle');
    if (button) button.setAttribute('aria-pressed', String(html.getAttribute('data-theme') === 'dark'));
  }

  document.addEventListener('DOMContentLoaded', sync);
  document.addEventListener('click', function (event) {
    var target = event.target;
    if (!(target instanceof Element) || !target.closest('#theme-toggle')) return;
    var next = html.getAttribute('data-theme') === 'dark' ? 'light' : 'dark';
    html.classList.add('theme-fading');
    html.setAttribute('data-theme', next);
    try {
      localStorage.setItem('theme', next);
    } catch (e) {
      /* private mode: the pick lasts for this page */
    }
    sync();
    window.setTimeout(function () {
      html.classList.remove('theme-fading');
    }, 400);
  });
})();
