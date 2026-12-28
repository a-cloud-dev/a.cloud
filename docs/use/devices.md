---
description: Your files, contacts, calendars and mail on phones and computers, and how to cut a lost device off.
---
# Phones and computers

You need the address of your a.cloud, the one you see in the browser, and your user name.

## Files

a.cloud works with the apps of Nextcloud, for phones and for computers.

1. Install the Nextcloud app on your device.
2. Enter the address of your a.cloud.
3. A page opens in the browser. Sign in there and allow the access.

On a computer the app keeps a folder in step with your a.cloud. On a phone you open your files in the app, and it can upload your photos.

A program that speaks WebDAV can open your files too. The address is `https://your.cloud/remote.php/dav/files/your-name/`, with an [app password](#app-passwords).

## Contacts and calendars

This works if your a.cloud has the apps Contacts and Calendar.

1. Make an [app password](#app-passwords).
2. On the device, add an account for contacts (CardDAV) or calendars (CalDAV).
3. Enter the address of your a.cloud, your user name and the app password.

Changes go both ways.

## Mail

If your a.cloud has the Mail app, mail programs can read and send your mail. They need an app password made for **Mail** alone. Ask your administrator for the names of the servers.

## App passwords

An app password lets one device in, without knowing your real password.

1. Open your picture, **Manage your account**, **Connected apps**.
2. Leave **For** at **Everything that syncs**, for files, contacts and calendars. Or choose one app, and the password opens only that one.
3. Name the device, for example "Laptop", and press **Create**.
4. Copy the password into the device now. It is shown only once.

![Connected apps: a new app password, and the list of those you have](../images/devices.webp)

Make one for each device. Then you can cut off one without touching the others.

## Stop a device

Under **Connected apps** find the device in **Your app passwords** and press **Revoke**. It is cut off at once. Files it has already downloaded stay on it.
