# Several radios, one log

One contest log, several copies of OpenVKCL. The usual case is a multi-operator field day or a second radio on the same PC. The copy that opens the `.ovkcl` is the host and the only writer. The others join it on the LAN, each on its own band, with its own radio. The implementation is [`src-tauri/src/multi.rs`](../src-tauri/src/multi.rs).

A copy is either the host or a client. Opening a log while joined is refused, and joining while a log is open is refused. Closing the log stops the host. Leaving the shared log releases that copy's band.

## Host

**New log** or **Open** starts a TCP listener. It binds port 7374, or port 0 when 7374 is already taken, so a second copy on the same PC can host nothing and still join the first. The share bar shows **Host** and the address other copies use.

The host sends a UDP broadcast about once a second to port 7375:

```text
openvkcl<TAB>{tcp port}<TAB>{contest name}<TAB>{callsign}
```

**Find** listens on 7375 for a couple of seconds and lists what it hears. A typed address still works when broadcasts do not cross the network. A bare address uses port 7374. `host:port` is used when the host did not get 7374.

The first thing a TCP connection receives is an offer: contest name, host callsign, the contest's bands, and who holds each band. **Check address** is that offer and nothing more. The connection used for Check is not a join.

## Clients

**Join a shared log** does not open a file. The operator types a callsign and picks a free band, or ticks **Scoreboard only** and sends no band. The host answers with the full log. From then on the client shows **Client** and that band, and every later write on the host is pushed out as a full log view.

Two copies may use the same callsign. The host tells them apart by a number it assigns, stored on the client as `client-number`. The next join from that copy sends the number back and takes the same band. A second copy that is already connected, even with the same callsign, is given a new number and is a separate station. The host remembers the next number in `client-numbers.json`.

A scoreboard is a client with an empty band. It sees the log. It cannot log, edit, delete, or hold a band.

## Bands

One station per band, both ways. A client cannot take the host's band or another client's band. The host cannot move onto a band a client holds, from the band control or by logging a contact. A radio set to follow will not move the entry line onto a taken band.

A seat is the client number, not the callsign. The band stays taken when the TCP connection drops. The seat is marked disconnected and the band is still held. **Leave** removes the seat and frees the band. A reconnect that presents the same client number claims that band again. Each claim has a generation, so a late close of the old socket does not release a band the new connection already holds.

## What the host writes

The client sends log, edit, delete, and band-change requests. The host applies them to the open log.

| Request | What the host does |
| --- | --- |
| Log | Checks the contact is on that client's band, stamps the operator call from the join, assigns the serial, runs the contest rules, and writes the row. |
| Edit | Allowed only when the stored contact and the edited contact are both on that client's band. The host writes the change. |
| Delete | Allowed only for a contact on that client's band. The host writes the delete. |
| Band | Moves that client's seat. Refused when the new band is held. |
| Check | Dupe and scoring preview. Nothing is written. |
| Export | Cabrillo, ADIF, or the score sheet, rendered by the host. The client saves the file. |

Setup, a new log, opening a log, and ADIF import stay on the host. After every successful log, edit, or delete the host sends the full log view to the joined clients.

Serial numbers and dupe rules run at the moment the host writes, against the combined log. A contact that waited offline is numbered after anything logged on the other bands while the link was down. A contact the host marks as a duplicate is still logged, with no points, and the client is told. A contact the host refuses is not written, and the client is shown the reason.

The host callsign is the operator on contacts logged at the host. A client's operator is the callsign it joined with, uppercased, not a separate name typed per contact.

## While the link is down

Log, edit, delete, and band changes are queued on the client when the host is offline. They are stored under that copy's files directory, and once the host has numbered the copy they live in `clients/{number}/multi-queue.json`. Check and export are not queued. A send that times out ("The host didn't answer", 8 seconds) is not queued either. The queue is sent in order when that same host accepts the connection again.

A queued contact the host then marks as a duplicate is logged, and the client shows that. Any other refusal drops that one queued request and shows the reason. The rest of the queue continues.

Joining a different host while items are waiting is refused until those items are discarded. **Leave** drops the connection and frees the band. It does not throw away a queue for the host just left. Discard is the separate action that clears a queue.

## What this does not do

The `.ovkcl` is not opened over a shared folder. SQLite on SMB or NFS will corrupt the file or miss a dupe. There is one file, written only by the host. Clients do not merge logs with each other, and nothing is sent off the LAN.
