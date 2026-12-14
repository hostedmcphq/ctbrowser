// The demo's ad script: a banner stuck to the bottom of the page, as many news sites have.
(function () {
  var bar = document.createElement("div");
  bar.className = "ad-wrapper sticky-ad";
  bar.innerHTML = '<a href="#"><img src="/img/adsbanner-loans.svg" alt="Advertisement" width="320" height="100"></a><button aria-label="Close ad">×</button>';
  document.body.appendChild(bar);
})();
