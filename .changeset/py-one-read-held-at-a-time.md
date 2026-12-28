---
'@nielspeter/eess-binding': patch
---

A run of eess-py's rules made right after a file of the project changed no longer holds the project twice in memory
(bug 1085). Inside two seconds of a change each rule reads the project again, because a file's time is not trusted until
it is two seconds old; the read that is not used again is now let go before the next is made, so such a run's peak
memory is that of any other run (1,743 MB to 895 MB on a project of 3,000 modules). The time such a run takes is
unchanged, and no answer changes.
