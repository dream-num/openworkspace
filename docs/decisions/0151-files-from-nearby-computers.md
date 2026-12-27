# 0151 The sync folder takes files from nearby computers

Date: 2026-12-28. Status: accepted.

## Context

The desktop client keeps chosen folders of Drive on the computer ([decision 0139](0139-native-desktop-client.md), DAT-17 to DAT-19). Colleagues in one office keep the same folders, so a large file that one of them saves comes over the office's line to the internet as often as there are colleagues. Dropbox has long taken such files from a computer in the same network (LAN sync). Whoever gets a file this way must have the right to it at that moment, and nobody else may learn anything from it.

## Decision

**The server judges, and the bytes go from one computer to the other.** A computer whose person turned this on tells the server its private address and gets a secret. Whoever is about to download a version asks the server, which gives a ticket for up to three computers of people who may read that file. A ticket names one version of one file, holds for a minute and for one connection, and is sealed for the computer that gives. Both derive the key of their exchange from it, so the giver asks the server nothing.

The alternative was TLS between the two computers with certificates that the server issues, and a question to the server for each ticket. It needs an authority for certificates and one call more per exchange, and is no safer: in both designs the server is the only one either side trusts.

**Nothing is believed.** Every block is compared with the server's SHA-256 before it is kept, and the whole file after it. Without a valid ticket the giver says nothing, and whoever only connects takes no place from others. It gives only what is exactly as both sides last agreed, and looks at the file before and after each read.

**Where a computer is, the server sees for itself.** The private address is what the computer says of itself, and a member could say any. So two computers are told of each other only when the server sees their requests come from one public address, from one /64 of IPv6, or both from networks of its own.

**No name goes over the network.** The computers send no broadcast, no list and no file name. The server keeps who is there as presence, which runs out by itself, and tells of a colleague's computer only somebody who may read the same file.

**Drive stays the way that always works.** A computer nearby that is slow, silent or gone costs less than half a second to reach and is then left alone for ten minutes. Drive goes on from the same block.

**Off on each computer, allowed by the organization.** `files.nearbyComputers` is on for the organization, and does nothing until a person turns it on for their computer. So an administrator has nothing to decide before anybody uses it, and can forbid it for all. No computer listens, connects or looks for a network before its person said yes, since macOS may ask them about the local network then.

**What no computer may keep goes from none to another.** A protected file has neither blocks nor tickets ([decision 0044](0044-protected-files-in-approved-browsers.md)). A program that works with a person's permission gets no ticket either.

## Consequences

A new version of a large file comes once over the office's line. When a file changed in one place, only the changed blocks of 4 MB come at all, from nearby or from Drive.

A withdrawn right ends new tickets at once, and one already given within a minute. The sizes and times of exchanges can be seen in the network. People who may read a file can learn the private address of a colleague's computer that has it. The secrets of present computers are in the server's bus for as long as they are present, at most an hour after the last word.

The server knows where a request comes from only as well as its installation says it. Behind a proxy that is missing in `WORKSPACE_TRUSTED_PROXIES` everybody seems to be in one place, and then the address that a computer names is all there is. In one's own network a member can still name another private address: whoever is there cannot open the ticket, and nothing they send passes the comparison with the server's hash. What is left is a connection to an address that did not ask for it. Two computers of one office do not find each other while one reaches the server over IPv4 and the other over IPv6.

Only private IPv4 addresses that begin with the same two numbers find each other. Files under 1 MB always come from Drive. Where a VPN is the default route, its network is the one that counts. The firewall of Windows may ask once before a computer can give.

The first ticket for a version is recorded as a download, as one from Drive is. How it is built stands in [Drive's design](../../modules/drive/DESIGN.md#downloads-by-blocks-and-from-computers-nearby-dt6), and what the two computers say to each other in [the contract](../../modules/drive/contracts/transfer.ts). Its tests are [`nearby.test.ts`](../../modules/drive/server/nearby.test.ts), [`file-transfer.test.ts`](../../apps/api/src/file-transfer.test.ts) and [`nearby.rs`](../../apps/desktop/sync/tests/nearby.rs).
