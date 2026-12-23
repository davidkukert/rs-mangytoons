-- Readers see when the next chapters come out. Off until someone chooses it,
-- as a date that was only for the staff would become public.
ALTER TABLE works ADD COLUMN show_schedule BOOLEAN NOT NULL DEFAULT false;
