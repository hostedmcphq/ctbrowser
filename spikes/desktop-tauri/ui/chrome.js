// The spike's chrome: an address field and the tab list, through the chrome-only commands.
const invoke = (cmd, args) => window.__TAURI_INTERNALS__.invoke(cmd, args);
const tabs = [];
document.getElementById('bar').addEventListener('submit', async (e) => {
  e.preventDefault();
  let url = document.getElementById('address').value.trim();
  if (!/^[a-z]+:/.test(url)) url = 'https://' + url;
  const label = await invoke('open_tab', {url});
  tabs.push(label);
  render();
});
function render() {
  const nav = document.getElementById('tabs');
  nav.replaceChildren(...tabs.map((label) => {
    const b = document.createElement('button');
    b.textContent = label;
    b.addEventListener('click', () => invoke('activate_tab', {label}));
    return b;
  }));
}
