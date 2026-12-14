(function(){if(window.top!==window||window.__ctRes||typeof window.__ctPost!=='function')return;window.__ctRes=1;
var P=window.__ctPost,seen=new Set(),q=[],t=0;
function add(u,k){if(!u)return;try{var a=new URL(u,document.baseURI);if(a.protocol!=='http:'&&a.protocol!=='https:')return;u=a.href}catch(e){return}
if(seen.has(u)||seen.size>3000)return;seen.add(u);q.push([u,k]);if(!t)t=setTimeout(flush,500)}
function flush(){t=0;if(!q.length)return;P(JSON.stringify({k:'res',h:location.href,r:q.splice(0,500)}));if(q.length)t=setTimeout(flush,500)}
var K={IMG:'img',SCRIPT:'script',IFRAME:'frame',LINK:'css',SOURCE:'img',VIDEO:'img',AUDIO:'img',EMBED:'frame',OBJECT:'frame'};
function el(n){var k=K[n.tagName];if(!k)return;if(n.tagName==='LINK'){if(/stylesheet/i.test(n.rel||''))add(n.href,k)}else add(n.src||n.data,k)}
function scan(r){if(r.nodeType!==1)return;el(r);var l=r.querySelectorAll('img,script[src],iframe[src],link[rel~=stylesheet],source[src],video[src],audio[src],embed,object');for(var i=0;i<l.length;i++)el(l[i])}
new MutationObserver(function(m){for(var i=0;i<m.length;i++){var x=m[i];if(x.type==='attributes')el(x.target);else for(var j=0;j<x.addedNodes.length;j++)scan(x.addedNodes[j])}})
.observe(document,{childList:true,subtree:true,attributes:true,attributeFilter:['src','href']});
var f=window.fetch;if(f)window.fetch=function(i){try{add(typeof i==='string'?i:(i&&i.url),'xhr')}catch(e){}return f.apply(this,arguments)};
var o=XMLHttpRequest.prototype.open;XMLHttpRequest.prototype.open=function(m,u){try{add(String(u),'xhr')}catch(e){}return o.apply(this,arguments)};
var b=navigator.sendBeacon;if(b)navigator.sendBeacon=function(u){try{add(String(u),'beacon')}catch(e){}return b.apply(navigator,arguments)};
})();
