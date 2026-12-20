// The default theme's Auto, Light and Dark (rust-09b). It does three things: reads the word the
// reader chose, sets the mode on <html> (data-mode), and answers the control in the footer. It
// keeps one word on the reader's own device, under one key, and sends nothing anywhere.
//
// It is loaded in <head>, as a file, before the page is drawn, so a kept "dark" on a light device
// is set before the first paint. With scripts off there is no control (it is hidden in the page)
// and the stylesheet follows the device.
(function () {
  "use strict";
  var KEY = "agent-tale-mode";
  var root = document.documentElement;
  var choice = "auto";

  try {
    var kept = window.localStorage.getItem(KEY);
    if (kept === "light" || kept === "dark") {
      choice = kept;
    }
  } catch (e) {
    // Storage refused: the control still works, for this page.
  }

  function apply() {
    if (choice === "light" || choice === "dark") {
      root.setAttribute("data-mode", choice);
    } else {
      root.removeAttribute("data-mode");
    }
  }
  apply();

  document.addEventListener("DOMContentLoaded", function () {
    var group = document.querySelector("[data-mode-control]");
    if (!group) {
      return;
    }
    var buttons = group.querySelectorAll("button[data-mode-choice]");
    function mark() {
      for (var i = 0; i < buttons.length; i++) {
        var pressed = buttons[i].getAttribute("data-mode-choice") === choice;
        buttons[i].setAttribute("aria-pressed", pressed ? "true" : "false");
      }
    }
    group.addEventListener("click", function (event) {
      var button = event.target.closest("button[data-mode-choice]");
      if (!button) {
        return;
      }
      choice = button.getAttribute("data-mode-choice");
      apply();
      try {
        if (choice === "auto") {
          window.localStorage.removeItem(KEY);
        } else {
          window.localStorage.setItem(KEY, choice);
        }
      } catch (e) {
        // Storage refused: the choice holds for this page.
      }
      mark();
    });
    mark();
    group.hidden = false;
  });
})();
