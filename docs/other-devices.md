# On a phone and under your own name

Out of the box, only your own machine can open Praetorium. This page shows how to let your phone or tablet in, and how to
give Praetorium a name and a certificate of your own.

## Let your phone in

Click the network button at the lower left; on a phone or in a narrow window it is under **More**. **Loopback** means this machine
only. Choose **All**, and Praetorium listens on every address of the machine and shows a QR code. Scan it with your phone,
and the phone is signed in from then on.

The first time, Windows asks whether others may reach Praetorium. Allow it for the kind of network you are in. If somebody
once said no, Windows doesn't ask again, and you have to change the rule in the settings of its firewall. The rule belongs
to the place where the program lies, so Windows asks again after you move it.

The QR code contains a key, and without that key nobody sees anything. **Forget all devices** makes a new one, and every
device has to scan again. Only the machine itself can change any of this; a phone can look, but not let others in.

Without a certificate, the connection isn't encrypted, so choose **All** only in a network you trust. It listens on
all addresses, including public IPv6 addresses if your machine has one that can be reached.

## Your own domain and certificate

If you have a domain and a certificate for it, Praetorium can use both, and the connection is encrypted. Write this at the
top of `settings.toml` in the [data folder](settings.md#the-data-folder) and start Praetorium again:

```toml
domain = "localhost.example.net"
lan_domain = "praetorium.example.net"
certificate = "/srv/praetorium-tls/fullchain.pem"
key = "/srv/praetorium-tls/key.pem"
```

`domain` is the name you use on the machine itself, and its DNS record should point to `127.0.0.1`. `lan_domain` is the
name other devices use, with records that point to the machine's address in your network. The QR code then leads to that name.
You can leave `lan_domain` out, and the QR code uses the machine's address, unencrypted.

The certificate has to cover both names, so a wildcard certificate for `*.example.net` is the easy way. The file holds the
whole chain with your own certificate first, and the key must not have a password. When you renew them, just replace the files;
Praetorium notices without a restart.

`http://127.0.0.1` and `http://localhost` go on working as before, so you can always get in on the machine itself.
