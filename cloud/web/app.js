const $ = (id) => document.getElementById(id)
const paths = {
  desktop: 'M3 4h18v13H3zM12 17v4M8 21h8',
  exit: 'M10 4H4v16h6M9 12h12m-5-5 5 5-5 5',
  upload: 'M4 15v5h16v-5M12 16V3M6 9l6-6 6 6',
  link: 'M10 13a4.5 4.5 0 0 0 7 0l3-3a4.5 4.5 0 0 0-6-7l-2 2M14 11a4.5 4.5 0 0 0-7 0l-3 3a4.5 4.5 0 0 0 6 7l2-2',
  search: 'M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0m-2 5 6 6',
  grid: 'M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM14 14h7v7h-7z',
  list: 'M4 5h1m4 0h11M4 12h1m4 0h11M4 19h1m4 0h11',
  folder: 'M2 5h8l3 3h9l-2 12H4zM4 12h16',
  lock: 'M5 10h14v11H5zM8 10V7a4 4 0 0 1 8 0v3m-4 5v2',
  close: 'M6 6l12 12M6 18 18 6',
  arrow: 'M4 12h16m-7-7 7 7-7 7',
  clock: 'M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M12 7v5l3 2',
  download: 'M4 15v5h16v-5M12 3v12M6 9l6 6 6-6',
  trash: 'M3 6h18M9 6V3h6v3M6 6l1 15h10l1-15M10 10v7m4-7v7',
  edit: 'M4 16 16 4l4 4L8 20H4zM13 7l4 4',
}
const icon = (k) =>
  '<svg viewBox="0 0 24 24" stroke="currentColor" fill="none" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="' +
  paths[k] +
  '"/></svg>'
document.querySelectorAll('[data-i]').forEach((i) => (i.innerHTML = icon(i.dataset.i)))
const shared = location.pathname.startsWith('/s/') ? location.pathname.slice(3) : null
const local = location.protocol === 'http:'
const share = (id) => location.origin + '/s/' + id
const direct = (id) => location.origin + '/i/' + id + '.png'
const size = (n) => (n > 1048575 ? (n / 1048576).toFixed(1) + ' MB' : Math.ceil(n / 1024) + ' KB')
const date = (n) => new Date(n).toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' })
const expiryOptions =
  '<option value="never">Never</option><option value="hour">In 1 hour</option><option value="day">In 1 day</option><option value="week">In 7 days</option><option value="month">In 30 days</option>'
const modal = $('modal')
let timer,
  serial = 0,
  searchTimer,
  previous = ''
function toast(message) {
  const t = $('toast')
  ;(modal.open ? modal : document.body).append(t)
  t.textContent = message
  t.hidden = false
  clearTimeout(timer)
  timer = setTimeout(() => (t.hidden = true), 3600)
}
const guard =
  (fn) =>
  async (...args) => {
    try {
      await fn(...args)
    } catch (e) {
      toast(e.message)
    }
  }
async function api(path, method = 'GET', data) {
  const headers = { 'X-Skrinsut': '1' }
  let body
  if (data instanceof File) {
    body = data
    headers['Content-Type'] = data.type
  } else if (data) {
    body = JSON.stringify(data)
    headers['Content-Type'] = 'application/json'
  }
  const r = await fetch('/api/' + path, { headers, method, body })
  if (!r.ok) {
    const info = await r.json().catch(() => ({}))
    throw Object.assign(new Error(info.error || 'Request failed. Try again.'), { status: r.status })
  }
  return path === 'connect' ? r.blob() : r.json()
}
async function copy(text) {
  try {
    await navigator.clipboard.writeText(text)
    toast(
      text.startsWith('#') ? text + ' copied' : local ? 'Local link copied · This PC only' : 'Link copied',
    )
  } catch {
    prompt('Copy this value', text)
  }
}
function popup(html, wide = false) {
  $('body').innerHTML = html
  modal.classList.toggle('wide', wide)
  if (!modal.open) modal.showModal()
  else modal.scrollTop = 0
}
$('close').onclick = () => modal.close()
modal.onclose = () => {
  $('body').replaceChildren()
  $('toast').hidden = true
}
modal.onclick = (e) => {
  const r = modal.getBoundingClientRect()
  if (
    e.target === modal &&
    (e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom)
  )
    modal.close()
}
function login() {
  previous = ''
  $('signin').hidden = false
  $('library').hidden = $('tools').hidden = $('foot').hidden = true
  $('items').replaceChildren()
  if (shared) {
    $('loginTitle').textContent = 'Protected screenshot'
    $('loginHelp').textContent = 'Enter the password from the person who shared this link.'
    $('keyLabel').textContent = 'Password'
    $('hint').hidden = true
  }
  $('key').focus()
}
$('access').onsubmit = guard(async (e) => {
  e.preventDefault()
  const key = $('key').value
  $('key').value = ''
  if (shared) {
    await api('unlock/' + shared, 'POST', { password: key })
    await showShared()
  } else {
    await api('login', 'POST', { key })
    await load()
  }
})
$('logout').onclick = guard(async () => {
  await api('logout', 'POST')
  location.replace('/')
})
$('connect').onclick = () => {
  popup(
    '<div class="pad"><h2>Connect desktop</h2><p>Upload directly from the Skrinsut capture toolbar.</p><ol><li>Download your settings file below.</li><li>Right-click the Skrinsut tray icon. Choose <strong>Skrinsut Cloud → Import server settings</strong>.</li><li>Select the file and confirm the server address. Press <kbd>Ctrl+D</kbd> in a capture to upload.</li></ol><small>This file contains your private upload key. Delete the downloaded copy after importing.</small><div class="actions"><button class="primary" id="config">' +
      icon('download') +
      'Download settings</button></div></div>',
  )
  $('config').onclick = guard(async () => {
    const url = URL.createObjectURL(await api('connect', 'POST'))
    const a = document.createElement('a')
    a.href = url
    a.download = 'Cloud.skrinsut'
    a.click()
    setTimeout(() => URL.revokeObjectURL(url), 5000)
  })
}
function card(item) {
  const el = document.createElement('article')
  el.className = 'card'
  el.innerHTML =
    '<button class="preview" aria-label="View screenshot"><img loading="lazy" alt=""><span class="badge">' +
    (item.locked ? icon('lock') : '') +
    (item.expires ? icon('clock') : '') +
    '</span></button><div class="details"><button class="name"></button><div class="meta"><span></span><button class="icon" aria-label="Copy share link" title="Copy share link">' +
    icon('link') +
    '</button></div></div>'
  const get = (s) => el.querySelector(s)
  get('img').src = '/thumb/' + item.id
  get('.name').textContent = item.title
  get('.name').onclick = get('.preview').onclick = () => viewer(item)
  get('.meta span').textContent = date(item.created) + ' · ' + size(item.size)
  get('.icon').onclick = () => copy(share(item.id))
  return el
}
async function load(more = false, background = false) {
  const n = ++serial
  const q = $('query').value.trim(),
    filter = $('filter').value
  const offset = more ? $('items').childElementCount : 0
  let result
  try {
    result = await api('images?' + new URLSearchParams({ q, filter, offset }))
  } catch (e) {
    if (e.status === 401) return login()
    throw e
  }
  if (n !== serial) return
  const snapshot = JSON.stringify([q, filter, result])
  if (background && (snapshot === previous || modal.open)) return
  previous = more ? '' : snapshot
  $('signin').hidden = true
  $('library').hidden = $('tools').hidden = $('foot').hidden = false
  $('location').textContent = local ? 'Local server · Links work on this PC only' : location.host
  const { total, count, bytes, images } = result
  $('stats').textContent = total + ' image' + (total === 1 ? '' : 's') + '  ·  ' + size(bytes) + ' stored'
  if (!more) $('items').replaceChildren()
  images.forEach((item) => $('items').append(card(item)))
  $('more').hidden = offset + images.length >= count
  $('empty').hidden = count > 0
  const filtered = q || filter !== 'all'
  $('emptyTitle').textContent = filtered ? 'No screenshots found' : 'Drop your first screenshot here'
  $('emptyHelp').hidden = !!filtered
  $('browse').innerHTML = filtered ? 'Clear filters' : icon('folder') + 'Choose images'
  $('browse').onclick = filtered
    ? () => {
        $('query').value = ''
        $('filter').value = 'all'
        guard(load)()
      }
    : choose
}
$('more').onclick = guard(() => load(true))
$('query').oninput = () => {
  clearTimeout(searchTimer)
  searchTimer = setTimeout(guard(load), 180)
}
$('filter').onchange = guard(() => load())
for (const k of ['grid', 'list'])
  $(k).onclick = () => {
    $('items').classList.toggle('list', k === 'list')
    for (const name of ['grid', 'list']) $(name).setAttribute('aria-pressed', String(name === k))
  }
function choose() {
  $('files').value = ''
  $('files').click()
}
$('upload').onclick = choose
$('files').onchange = (e) => prepare([...e.target.files])
function prepare(files) {
  if (!files.length || $('library').hidden || modal.open) return
  if (
    files.some(
      (f) => !['image/png', 'image/jpeg', 'image/webp'].includes(f.type) || f.size > 20 * 1024 * 1024,
    )
  )
    return toast('Choose PNG, JPEG or WebP files up to 20 MiB each.')
  popup(
    '<form id="send" class="pad"><h2>Upload images</h2><p id="filenames"></p><label for="expiration">Expire links</label><select id="expiration">' +
      expiryOptions +
      '</select><p>Anyone with a link can view that image. You can set a password in Edit after uploading.</p><div class="actions"><button class="primary" id="sendBtn">' +
      icon('upload') +
      'Upload</button></div></form>',
  )
  $('filenames').textContent = files.length === 1 ? files[0].name : files.length + ' images'
  $('send').onsubmit = guard(async (e) => {
    e.preventDefault()
    const btn = $('sendBtn'),
      expiry = $('expiration').value
    btn.disabled = true
    let last
    try {
      while (files.length) {
        btn.textContent = 'Uploading · ' + files.length + ' left'
        const file = files[0]
        last = await api(
          'images?' + new URLSearchParams({ title: file.name.replace(/\.[^.]+$/, ''), expiry }),
          'POST',
          file,
        )
        files.shift()
      }
      $('query').value = ''
      $('filter').value = 'all'
      modal.close()
      await load()
      toast('Upload complete')
    } finally {
      btn.disabled = false
      btn.textContent = 'Upload'
      if (files.length && last) await load()
    }
  })
}
document.ondragover = (e) => {
  e.preventDefault()
  if (!modal.open && !$('library').hidden) $('drop').hidden = false
}
document.ondragleave = (e) => {
  if (!e.relatedTarget) $('drop').hidden = true
}
document.ondrop = (e) => {
  e.preventDefault()
  $('drop').hidden = true
  prepare([...e.dataTransfer.files])
}
document.onpaste = (e) => {
  if (e.clipboardData.files.length) prepare([...e.clipboardData.files])
}
function viewer(item) {
  const html =
    '<div class="viewer"><img id="photo" alt="Screenshot"></div><div class="readout"><canvas id="chip" width="18" height="18" hidden></canvas><span id="read">Point at the image to inspect colors. Click to copy HEX.</span></div><div class="info"><div><h2 id="title"></h2><p id="info"></p></div><div class="actions"><button id="link" class="primary">' +
    icon('link') +
    'Copy link</button><button id="direct">Direct PNG</button><a id="download" class="button icon" aria-label="Download PNG" title="Download PNG">' +
    icon('download') +
    '</a>' +
    (shared
      ? ''
      : '<button id="edit">' +
        icon('edit') +
        'Edit</button><button class="icon danger" id="delete" title="Delete" aria-label="Delete">' +
        icon('trash') +
        '</button>') +
    '</div></div>'
  if (shared) {
    $('shared').hidden = $('signin').hidden = true
    $('shared').className = 'box'
    $('shared').innerHTML = html
    $('shared').hidden = false
  } else popup(html, true)
  $('title').textContent = item.title
  $('info').textContent =
    item.w +
    ' × ' +
    item.h +
    ' · ' +
    size(item.size) +
    (item.locked ? ' · Password protected' : '') +
    (item.expires ? ' · Expires ' + date(item.expires) : '')
  const photo = $('photo')
  photo.src = direct(item.id)
  photo.onerror = () => ($('read').textContent = 'Image unavailable. The link may have expired.')
  $('link').onclick = () => copy(share(item.id))
  $('direct').hidden = !!item.locked
  $('direct').onclick = () => copy(direct(item.id))
  $('download').href = direct(item.id) + '?download'
  const chip = $('chip'),
    ctx = chip.getContext('2d', { willReadFrequently: true })
  function inspect(e) {
    if (!photo.naturalWidth) return
    const r = photo.getBoundingClientRect()
    const x = Math.min(item.w - 1, Math.max(0, Math.floor(((e.clientX - r.x) * item.w) / r.width)))
    const y = Math.min(item.h - 1, Math.max(0, Math.floor(((e.clientY - r.y) * item.h) / r.height)))
    ctx.clearRect(0, 0, 18, 18)
    ctx.imageSmoothingEnabled = false
    ctx.drawImage(photo, x, y, 1, 1, 0, 0, 18, 18)
    const [a, b, c, d] = ctx.getImageData(0, 0, 1, 1).data
    const hex =
      '#' +
      [a, b, c]
        .map((v) => v.toString(16).padStart(2, '0'))
        .join('')
        .toUpperCase()
    chip.hidden = false
    $('read').textContent =
      hex + '   ·   rgba(' + [a, b, c, +(d / 255).toFixed(2)].join(', ') + ')   ·   Click to copy HEX'
    return hex
  }
  photo.onpointermove = inspect
  photo.onclick = (e) => {
    const hex = inspect(e)
    if (hex) copy(hex)
  }
  if (!shared) {
    $('edit').onclick = () => edit(item)
    $('delete').onclick = () => {
      popup(
        '<div class="pad"><h2>Delete this screenshot?</h2><p>The image and its links will stop working. This cannot be undone.</p><div class="actions"><button id="back">Cancel</button><button class="danger" id="confirm">Delete screenshot</button></div></div>',
      )
      $('back').onclick = () => viewer(item)
      $('confirm').onclick = guard(async () => {
        await api('images/' + item.id, 'DELETE')
        modal.close()
        await load()
        toast('Screenshot deleted')
      })
    }
  }
}
function edit(item) {
  popup(
    '<form class="pad" id="settings"><h2>Edit screenshot</h2><label for="rename">Title</label><input id="rename" maxlength="100" required><label for="expiration">Expiration</label><select id="expiration"><option value="">Keep current setting</option>' +
      expiryOptions +
      '</select><label for="pass">Link password</label><input id="pass" type="password" minlength="8" maxlength="200" autocomplete="new-password" placeholder="At least 8 characters"><p id="pwhelp"></p><div class="actions"><button class="primary">Save changes</button>' +
      (item.locked ? '<button type="button" class="danger" id="remove">Remove password</button>' : '') +
      '</div></form>',
  )
  $('rename').value = item.title
  $('pwhelp').textContent = item.locked
    ? 'Leave blank to keep the existing password.'
    : 'Leave blank to allow access by link.'
  let remove = false
  if (item.locked)
    $('remove').onclick = () => {
      remove = !remove
      $('pass').disabled = remove
      $('remove').textContent = remove ? 'Undo removal' : 'Remove password'
      $('pwhelp').textContent = remove
        ? 'After saving, anyone with the link can view this image.'
        : 'Leave blank to keep the existing password.'
    }
  $('settings').onsubmit = guard(async (e) => {
    e.preventDefault()
    await api('images/' + item.id, 'PATCH', {
      title: $('rename').value,
      expiry: $('expiration').value || undefined,
      password: remove ? null : $('pass').value || undefined,
    })
    modal.close()
    await load()
    toast('Changes saved')
  })
}
async function showShared() {
  try {
    viewer(await api('view/' + shared))
  } catch (e) {
    if (e.status === 403) return login()
    $('missing').hidden = false
    $('signin').hidden = true
  }
}
guard(async () => {
  if (shared) return showShared()
  if (location.hash.startsWith('#login=')) {
    const key = location.hash.slice(7)
    history.replaceState(null, '', '/')
    try {
      await api('login', 'POST', { key })
    } catch {
      toast('Sign in with your owner key.')
    }
  }
  await load()
})()
window.onfocus = () => {
  if (!modal.open && !$('library').hidden && $('items').childElementCount <= 30) guard(load)()
}
// A desktop upload can finish just after the gallery regains focus.
setInterval(() => {
  if (!document.hidden && !modal.open && !$('library').hidden && $('items').childElementCount <= 30) {
    load(false, true).catch(() => {})
  }
}, 8000)
