// This page is separate from the owner form and all shared screenshots.
const widget = document.getElementById('challenge')
const statusText = document.getElementById('status')
const retry = document.getElementById('retry')
retry.onclick = () => location.replace('/')
function failed(message = 'Verification could not load. Check your connection and try again.') {
  statusText.textContent = message
  widget.hidden = true
  retry.hidden = false
  return true
}
async function verify(token) {
  statusText.textContent = 'Verifying…'
  try {
    const res = await fetch('/api/challenge', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json', 'X-Skrinsut': '1' },
      body: JSON.stringify({ token }),
      signal: AbortSignal.timeout(12000),
    })
    if (!res.ok) return failed((await res.json()).error)
    location.replace('/')
  } catch {
    failed('Verification is unavailable. Try again shortly.')
  }
}
const script = document.createElement('script')
script.src = 'https://challenges.cloudflare.com/turnstile/v0/api.js?render=explicit'
script.onerror = () => failed()
script.onload = () => {
  window.turnstile.render(widget, {
    sitekey: widget.dataset.sitekey,
    action: 'owner_login',
    theme: 'dark',
    size: widget.clientWidth < 300 ? 'compact' : 'normal',
    callback: verify,
    'error-callback': () => failed(),
    'expired-callback': () => failed('Verification expired. Try again.'),
  })
}
document.head.append(script)
