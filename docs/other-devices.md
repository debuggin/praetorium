# On your phone, and with a domain of your own

At first, only your own machine can open Praetorium. This page shows you how to let your phone or tablet in, and how to use a
domain and a certificate of your own.

## Let your phone in

On the computer Praetorium runs on, click the network button at the bottom left. In a narrow window it's under **More**.
**Loopback** means this machine only. Choose **All**, and Praetorium listens on every address of the machine and shows a QR
code. Scan it with your phone, and the phone stays signed in from then on.

The first time, Windows asks whether other devices may reach Praetorium. Allow it for the kind of network you're on. If
you've said no before, Windows won't ask again, and you'll have to change the rule in its firewall settings. The rule is tied
to where the program is, so if you move it, Windows asks again.

![An agent is opened on a phone, and then the usage](images/phone-task.gif)

The QR code contains a key, and nobody sees anything without that key. **Forget all devices** makes a new one, and every
device has to scan again. Only the machine itself can change any of this. A phone can look, but it can't let anyone else in.

Without a certificate, the connection isn't encrypted, so only choose **All** on a network you trust. Praetorium remembers
the choice, even after a restart. If it's on a laptop, switch back to **Loopback** before you take it to a café, which also
cuts off every other device at once. **All** really does mean all addresses, including a public IPv6 address if your machine
has one that can be reached.

## Your own domain and certificate

If you have a domain and a certificate for it, Praetorium can use them, and the connection is encrypted. Write this at the
top of `settings.toml` in the [data folder](settings.md#the-data-folder) and restart Praetorium:

```toml
domain = "localhost.example.net"
lan_domain = "praetorium.example.net"
certificate = "/srv/praetorium-tls/fullchain.pem"
key = "/srv/praetorium-tls/key.pem"
```

`domain` is the name you use on the machine itself, and its DNS record should point to `127.0.0.1`. The page is then at
`https://localhost.example.net:8790`. If you'd rather not type the number, set `port = 443`.

`lan_domain` is the name for your other devices, and its records should point to the machine's address in your network. The
QR code then leads to that name. From that moment, other devices only get in under that name and encrypted, and the old
address stops working, so scan the code again on each of them. You can also leave `lan_domain` out. The QR code then keeps
using the machine's address, unencrypted.

The certificate has to cover both names, so the easy way is a wildcard certificate for `*.example.net`. The file needs the
whole chain with your own certificate first, and the key must not have a password. When you renew them, just replace the
files. Praetorium notices without a restart.

`http://127.0.0.1:8790` and `http://localhost:8790` still work as before, so you can always get in on the machine itself.
