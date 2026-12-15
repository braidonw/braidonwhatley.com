// Progressive enhancement for the chess puzzle.
//
// Every square and button on the puzzle is an ordinary link, so the page works
// with scripts off. With scripts on, a click fetches the next page in the
// background and swaps in just the puzzle, which keeps the scroll position.
(() => {
  "use strict";

  const SELECTOR = "[data-puzzle]";
  if (!document.querySelector(SELECTOR) || !window.fetch || !window.DOMParser) return;

  let busy = false;

  document.addEventListener("click", async (event) => {
    const link = event.target.closest(`${SELECTOR} a[href]`);
    if (!link || event.defaultPrevented || event.button !== 0) return;
    if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;

    event.preventDefault();
    if (busy) return;
    busy = true;

    try {
      const response = await fetch(link.href, { headers: { Accept: "text/html" } });
      if (!response.ok) throw new Error(`unexpected status ${response.status}`);

      const page = new DOMParser().parseFromString(await response.text(), "text/html");
      const next = page.querySelector(SELECTOR);
      const current = document.querySelector(SELECTOR);
      if (!next || !current) throw new Error("no puzzle in the response");

      const square = link.dataset.sq;
      current.replaceWith(next);
      document.title = page.title;
      history.replaceState(null, "", response.url);

      // Keep keyboard focus where it was: on the same square if it is still a
      // link, otherwise on the puzzle itself.
      const target = square ? next.querySelector(`a[data-sq="${square}"]`) : null;
      (target || next).focus({ preventScroll: true });
    } catch (_error) {
      window.location.assign(link.href);
    } finally {
      busy = false;
    }
  });
})();
