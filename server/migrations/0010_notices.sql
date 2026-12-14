-- Door-screen notices, speakers, classification and room wayfinding.
-- (events.agenda already holds timed speaker slots; the clock-time programme is `timeline`.)
ALTER TABLE events ADD COLUMN speakers TEXT;
ALTER TABLE events ADD COLUMN notices TEXT;
ALTER TABLE events ADD COLUMN classification TEXT;
ALTER TABLE events ADD COLUMN show_agenda INTEGER NOT NULL DEFAULT 0;
ALTER TABLE events ADD COLUMN timeline TEXT;
ALTER TABLE events ADD COLUMN notice_note TEXT;
ALTER TABLE rooms ADD COLUMN wayfinding TEXT;
ALTER TABLE rooms ADD COLUMN default_notices TEXT;
