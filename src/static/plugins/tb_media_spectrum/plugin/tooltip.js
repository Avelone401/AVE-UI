if (!mediaSession) return "";
return mediaSession.author ? mediaSession.title + " – " + mediaSession.author : mediaSession.title;
