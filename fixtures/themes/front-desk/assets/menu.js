// The phone menu is a <details>: it opens and closes without this script.
// This adds two things: Escape closes it, and so does a click outside it.
(function () {
  var menu = document.getElementById('nav-menu');
  if (!menu) return;
  var summary = menu.querySelector('summary');
  document.addEventListener('keydown', function (event) {
    if (event.key === 'Escape' && menu.open) {
      menu.open = false;
      if (summary) summary.focus();
    }
  });
  document.addEventListener('click', function (event) {
    if (menu.open && event.target instanceof Node && !menu.contains(event.target)) menu.open = false;
  });
})();
