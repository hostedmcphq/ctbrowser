(function(){if(window.top!==window||window.__ctHost||typeof window.__ctPost!=='function')return;window.__ctHost=1;
var run=__CT_RUNNER__;
window.__ctApply=function(p){if(!p)return;if(p.generichide)window.__ctGenericHide=true;
if(p.css){var s=document.createElement('style');s.textContent=p.css;(document.head||document.documentElement).appendChild(s)}
if(p.procedural&&p.procedural.length)run(p.procedural);
if(p.script){try{(0,eval)('(function(){\nconst scriptletGlobals = {};\n'+p.script+'\n})();')}catch(e){}}};
window.__ctPost(JSON.stringify({k:'cosmetic',h:location.href}));})();
