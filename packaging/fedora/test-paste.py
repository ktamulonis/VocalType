"""No desktop session required. Ensure paste is permission and focus gated."""
from unittest.mock import Mock
from vocaltype_paste import Paste

p = Paste(Mock())
p.invoke = Mock()
p.clipboard = Mock(return_value=False)
native = Mock()
assert not p.paste(native, "test")
p.clipboard.assert_not_called()
p.ready = True
p.session = "/session/test"
assert not p.paste(native, "old clipboard")
p.invoke.assert_not_called()
p.clipboard.return_value = True
native.paste_target.side_effect = [True, False]
assert not p.paste(native, "test")
p.invoke.assert_not_called()
native.paste_target.side_effect = None
assert not p.paste(native, "line\n")
assert p.paste(native, "sample")
assert [(c.args[0],c.args[1].unpack()[2:]) for c in p.invoke.call_args_list] == [
    ("NotifyKeyboardKeycode", pair) for pair in [(29,1),(47,1),(47,0),(29,0)]]
p.response(None,None,p.session,None,"Closed",None)
assert not p.ready
print("Permission, changed focus, Ctrl+V only and session close passed")
