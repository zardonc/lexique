(async () => {
  const checks = [];
  const assert = (name, condition) => {
    if (!condition) throw new Error(name);
    checks.push(name);
  };
  const select = document.querySelector('#studio-page-select');
  const navigate = page => {
    select.value = page;
    select.dispatchEvent(new Event('change'));
  };
  for (const theme of ['e-ink', 'gray-eink', 'neo-ink']) {
    document.querySelector('[data-set-theme="' + theme + '"]').click();
    for (const option of select.options) {
      navigate(option.value);
      await new Promise(requestAnimationFrame);
      const main = document.querySelector('main');
      assert(theme + '/' + option.value + ': no horizontal page overflow', main.scrollWidth <= main.clientWidth + 1);
      assert(theme + '/' + option.value + ': named buttons', [...document.querySelectorAll('button')].filter(el => el.getClientRects().length).every(el => el.getAttribute('aria-label') || el.innerText.trim()));
      assert(theme + '/' + option.value + ': named fields', [...main.querySelectorAll('input, textarea, select')].every(el => el.getAttribute('aria-label') || el.labels?.length));
    }
  }
  navigate('dictionary-eink');
  const trigger = document.querySelector('#dict-license-btn');
  trigger.focus(); trigger.click();
  assert('dialog focus', document.activeElement.id === 'close-m');
  assert('dialog isolates background', document.querySelector('#desktop-window').inert);
  const close = document.querySelector('#close-m');
  close.dispatchEvent(new KeyboardEvent('keydown', {key: 'Tab', bubbles: true, cancelable: true}));
  assert('dialog tab wraps', document.activeElement === close);
  close.dispatchEvent(new KeyboardEvent('keydown', {key: 'Escape', bubbles: true, cancelable: true}));
  assert('dialog closes with Escape', !document.querySelector('#lx-modal-backdrop').classList.contains('open'));
  assert('dialog restores focus', document.activeElement === trigger);
  assert('dialog restores background', !document.querySelector('#desktop-window').inert);
  navigate('notebook');
  document.querySelector('#nb-save').click();
  let editor = document.querySelector('#nb-editor');
  const previous = editor.value;
  editor.focus(); editor.value += ' Test';
  editor.setSelectionRange(editor.value.length, editor.value.length);
  const caret = editor.selectionStart;
  editor.dispatchEvent(new Event('input', {bubbles: true}));
  editor = document.querySelector('#nb-editor');
  assert('notebook typing retains focus', document.activeElement === editor);
  assert('notebook typing retains caret', editor.selectionStart === caret);
  assert('notebook rows are keyboard buttons', document.querySelectorAll('button[data-nb-item]').length === 4);
  editor.value = previous; editor.dispatchEvent(new Event('input', {bubbles: true}));
  document.querySelector('#nb-save').click();
  navigate('dictionary-eink');
  assert('header fits', document.querySelector('.lx-titlebar').scrollWidth <= document.querySelector('.lx-titlebar').clientWidth + 1);
  assert('studio fits', document.querySelector('.studio-bar').scrollWidth <= innerWidth + 1);
  return {width: innerWidth, passed: checks.length, failures: 0};
})();
