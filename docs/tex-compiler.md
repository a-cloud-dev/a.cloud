# LaTeX-Compiler

Der optionale Linux-Sidecar stellt einen lokalen Compiler über einen privaten Unix-Socket bereit. Ohne die Compose-Erweiterung bleibt der Server ohne diesen Compiler.

## Start

Die Basis-Konfiguration wie üblich mit `deploy/setup.sh` vorbereiten. Anschließend aus dem Repository starten.

```sh
docker compose --env-file deploy/.env -f deploy/compose.yml -f deploy/compose.tex.yml up --build -d
```

Im Plugin-Store die TeX-Erweiterung konfigurieren und die serverseitige Kompilierung aktivieren (`server_tex_enabled`). Der Socket allein aktiviert sie nicht. Beide Container verwenden `TEX_COMPILER_SOCKET=/run/acloud-tex/compile.sock`. a.cloud kann auch bei einem Ausfall des Workers starten. Der Editor bietet die Server-Compiler erst nach erfolgreicher Verbindungsprüfung an.

Das Image enthält Debian TeX Live Full, Biber und Schriftarten. Der Worker läuft ohne Netzwerk und mit schreibgeschütztem Root-Dateisystem als UID 65532. Ein privates Volume enthält den Socket, das der Server schreibgeschützt einbindet. Docker übernimmt beim ersten Start die Eigentümerschaft aus dem Image. Für temporäre Dateien stehen 512 MiB im Arbeitsspeicher zur Verfügung.

## Betrieb

Der Linux-Kernel muss mindestens Landlock ABI 4 unterstützen und die Container-Sicherheitskonfiguration muss die benötigten Landlock-Systemaufrufe zulassen. Der Compiler begrenzt die Laufzeit auf 90 Sekunden. Die Standardgrenzen des Containers sind 2 CPUs, 2 GiB RAM und 128 Prozesse. `TEX_CPUS` und `TEX_MEMORY` können in der Compose-Umgebung angepasst werden.

Der Server hält einen begrenzten, prozessinternen Cache für identische PDF- und Bibliografie-Anfragen im jeweiligen Gültigkeitsbereich. Er wird beim Neustart geleert. Der Sidecar benötigt keinen veröffentlichten Port.
