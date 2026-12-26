" Only exchange literal text and cursor metadata with the local hold helper.
if exists('g:loaded_vocaltype') || empty($XDG_RUNTIME_DIR) || !has('channel') || !has('timers')
  finish
endif
let g:loaded_vocaltype = 1
let s:path = $XDG_RUNTIME_DIR .. '/vocaltype-vim-' .. getpid()
let s:epoch = 0

function! s:poll(timer) abort
  let current = mode(1)
  if current !=# 'i' && !(current ==# 'n' && get(b:, 'vocaltype_new', 0)
        \ && !&modified && line('$') == 1 && empty(getline(1)))
    return
  endif
  if !&modifiable || &readonly || &buftype !=# '' || pumvisible()
        \ || getftype(s:path) !=# 'socket'
    return
  endif
  silent! let channel = ch_open('unix:' .. s:path, {'mode': 'nl', 'timeout': 200})
  if !exists('channel') || ch_status(channel) !=# 'open'
    return
  endif
  try
    let state = [current, s:epoch, win_getid(), bufnr(), b:changedtick, line('.'), col('.')]
    call ch_sendraw(channel, json_encode(state) .. "\n")
    let msg = ch_read(channel)
    if empty(msg)
      return
    endif
    let req = json_decode(msg)
    if req.state !=# state || type(req.text) != v:t_string || empty(req.text)
          \ || req.text =~# '[[:cntrl:]]' || mode(1) !=# current
      return
    endif
    let pos = col('.') - 1
    let original = getline('.')
    if setline('.', strpart(original, 0, pos) .. req.text .. strpart(original, pos)) == 0
      if current ==# 'n'
        call feedkeys('A', 'in')
      else
        call cursor(line('.'), pos + strlen(req.text) + 1)
      endif
      call ch_sendraw(channel, "ok\n")
      redraw
    endif
  finally
    call ch_close(channel)
  endtry
endfunction

augroup vocaltype_hold
  autocmd!
  autocmd BufNewFile * let b:vocaltype_new = 1
  autocmd BufReadPost,BufWritePost * unlet! b:vocaltype_new
  autocmd InsertEnter,InsertLeave,BufLeave * let s:epoch += 1
augroup END
let s:timer = timer_start(100, function('s:poll'), {'repeat': -1})
