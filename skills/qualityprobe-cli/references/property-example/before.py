"""A synthetic implementation with three independent mistakes."""


class Refunds:
    def __init__(self):
        self.posts = []

    def submit(self, key, amount):
        if amount > 100:
            return "rejected"
        seen = any(previous == key for previous, _ in self.posts)
        self.posts.append((key, amount))
        return "duplicate" if seen else "accepted"

    def total(self):
        return sum(amount for _, amount in self.posts)
